//! Writing to a place inside a place: `t.v[1] = 0`, `dots[2].x += 5`,
//! `r.a.b = 1`.
//!
//! Every index and the right-hand side are evaluated first, while the variable
//! is whole. Then the part is taken out of what holds it, changed under a name
//! of its own by the ordinary assignment, and put back. Taken out, not copied:
//! a loop that fills `r.x[i]` copies nothing.

use crate::*;
use qu_syntax::PathStep;

/// The way from one value to a part that holds values itself.
enum Key {
    /// A field of a record or an entry of a dict.
    Entry(String),
    /// A property of a widget; it is read and set, not taken out.
    Widget(String),
    Item(usize),
}

/// What is written at the end of the way.
enum Last {
    Field(String),
    Index(Vec<Idx>),
    /// Rows and columns of a table.
    Cells(Vec<usize>, Vec<String>),
}

struct Place {
    keys: Vec<Key>,
    last: Last,
}

/// How many elements, rows and columns there are, for `end`.
fn extent(v: &Value) -> (usize, usize, usize) {
    match v {
        Value::Mat(m) => (m.len(), m.rows(), m.cols()),
        Value::CMat(m) => (m.len(), m.rows(), m.cols()),
        Value::Table(t) => (t.nrows(), t.nrows(), t.ncols()),
        Value::Vec(x) => (x.len(), x.len(), 1),
        Value::Signal(x, _, _) => (x.len(), x.len(), 1),
        Value::CVec(x) => (x.len(), x.len(), 1),
        Value::Mask(x) => (x.len(), x.len(), 1),
        Value::List(x) => (x.len(), x.len(), 1),
        Value::Quantity(inner, _) => extent(inner),
        _ => (0, 0, 0),
    }
}

fn step_text(step: &PathStep) -> String {
    match step {
        PathStep::Field(f) => format!(".{f}"),
        PathStep::Index(_) => "[...]".to_string(),
    }
}

impl Interp {
    pub(crate) fn exec_path_assign(&mut self, name: &str, path: &[PathStep], op: &str, rhs: &Expr) -> R<()> {
        let mut kept = Vec::new();
        let r = self.write_place(name, path, op, rhs, &mut kept);
        for k in kept {
            self.var_drop(&k);
        }
        r
    }

    fn write_place(&mut self, name: &str, path: &[PathStep], op: &str, rhs: &Expr, kept: &mut Vec<String>) -> R<()> {
        let place = self.find_place(name, path, kept)?;
        let v = self.eval(rhs)?;
        let rhs = self.as_expr(v, kept);
        let noted = self.every_on && self.writes_to_global(name) && !self.frames.last().is_some_and(|f| f.contains_key(name));
        if !noted {
            return self.write_at(name, &place.keys, &place.last, op, &rhs);
        }
        // Only a part was written, see `exec_index_assign_noted`.
        let before = self.partial_write.replace(name.to_string());
        let r = self.write_at(name, &place.keys, &place.last, op, &rhs);
        self.partial_write = before;
        if r.is_ok() {
            self.write_notes.push(match (place.keys.first(), &place.last) {
                (None, Last::Cells(_, columns)) if columns.len() == 1 => on_events::WriteNote::Field(name.to_string(), columns[0].clone()),
                (Some(Key::Entry(k) | Key::Widget(k)), _) => on_events::WriteNote::Field(name.to_string(), k.clone()),
                (None, Last::Cells(_, _)) => on_events::WriteNote::Whole(name.to_string()),
                (Some(Key::Item(i)), _) => on_events::WriteNote::Index(name.to_string(), vec![Some(*i as f64)]),
                _ => on_events::WriteNote::Whole(name.to_string()),
            });
        }
        r
    }

    /// A value that is already known, as an expression.
    fn as_expr(&mut self, v: Value, kept: &mut Vec<String>) -> Expr {
        match v {
            Value::Num(x) => Expr::Float(x),
            Value::Bool(b) => Expr::Bool(b),
            Value::Str(s) => Expr::RawStr(s.to_string()),
            v => {
                // No name in a script has a space. Each value has its own: the
                // right side may run a handler that writes to a place, too.
                static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
                let name = format!("value {}", NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
                self.var_put(&name, v);
                kept.push(name.clone());
                Expr::Name(name)
            }
        }
    }

    fn known_index(&mut self, idx: &Idx, len: usize, kept: &mut Vec<String>) -> R<Idx> {
        Ok(match self.eval_idx(idx, len)? {
            EvaluatedIdx::Expr(v) => Idx::Expr(self.as_expr(v, kept)),
            EvaluatedIdx::Slice { lo, hi, step } => {
                let [lo, hi, step] = [lo, hi, step].map(|v| v.map(|v| self.as_expr(v, kept)));
                Idx::Slice { lo, hi, step }
            }
        })
    }

    fn find_place(&mut self, name: &str, path: &[PathStep], kept: &mut Vec<String>) -> R<Place> {
        let mut here = match self.var_get(name) {
            Some(Value::Lazy(_)) => self.eval(&Expr::Name(name.to_string()))?,
            Some(v) => v.clone(),
            None => return e(format!("`{name}` is not defined")),
        };
        let mut who = name.to_string();
        let mut keys = Vec::new();
        let (last, inner) = path.split_last().expect("a path has two steps or more");
        for (k, step) in inner.iter().enumerate() {
            let at_end = k + 1 == inner.len();
            let entry = |r: &[(String, Value)], key: &str| match r.iter().find(|(f, _)| f == key) {
                Some((_, v)) => Ok(v.clone()),
                None => e(format!("`{who}` has no `{key}` -- it has: {}", assign_ops::key_list(r.iter().map(|(f, _)| f.as_str())))),
            };
            let (key, next) = match (&here, step) {
                (Value::Record(_), PathStep::Field(f)) if gui::handle_id(&here).is_some() => {
                    let id = gui::handle_id(&here).unwrap_or_default().to_string();
                    (Key::Widget(f.clone()), self.gui_get(&id, f)?)
                }
                (Value::Record(r), PathStep::Field(f)) => (Key::Entry(f.clone()), entry(r, f)?),
                (Value::Dict(_), PathStep::Field(f)) => return e(format!("a dict has no fields: write `{who}[\"{f}\"]`")),
                (Value::Record(_) | Value::Dict(_), PathStep::Index(ix)) => {
                    let [Idx::Expr(ex)] = ix.as_slice() else {
                        return e(format!("`{who}` takes one key, not a slice or two indices"));
                    };
                    let key = collections::dict_key(&self.eval(ex)?)?;
                    let v = match &here {
                        Value::Record(r) => entry(r, &key)?,
                        Value::Dict(d) => entry(d, &key)?,
                        _ => unreachable!("matched above"),
                    };
                    (Key::Entry(key), v)
                }
                (Value::List(xs), PathStep::Index(ix)) => {
                    let [ix] = ix.as_slice() else { return e(format!("the list `{who}` takes one index")) };
                    let Sel::Scalar(i) = self.resolve_sel(ix, xs.len())? else {
                        return e(format!("`{who}[...]{} = ...` writes to one element of the list at a time -- `for i = 0:length({who})-1`", step_text(&path[k + 1])));
                    };
                    let Some(v) = xs.get(i) else {
                        return e(format!("index {i} is outside 0..{} for a list of {} elements", xs.len().saturating_sub(1), xs.len()));
                    };
                    (Key::Item(i), v.clone())
                }
                (Value::Table(t), step) if at_end => {
                    let column = match step {
                        PathStep::Field(f) => Some(f.clone()),
                        PathStep::Index(ix) => match ix.as_slice() {
                            [ix] => match self.eval_idx(ix, t.nrows())? {
                                EvaluatedIdx::Expr(Value::Str(f)) if t.index_col_name().is_none() => Some(f.to_string()),
                                // `t[rows].v = x`, `t[rows]["v"] = x`
                                at => {
                                    let named = match last {
                                        PathStep::Field(f) => Some(f.clone()),
                                        PathStep::Index(ix) => match ix.as_slice() {
                                            [Idx::Expr(ex)] => match self.eval(ex)? {
                                                Value::Str(f) => Some(f.to_string()),
                                                _ => None,
                                            },
                                            _ => None,
                                        },
                                    };
                                    let Some(f) = named else {
                                        return e(format!("write rows and column in one bracket: `{who}[rows, \"column\"] = value`"));
                                    };
                                    let rows = match self.table_rows_at(t, ix, at)? {
                                        table_ops::Rows::One(r) => vec![r],
                                        table_ops::Rows::Many(rows) => rows,
                                    };
                                    return Ok(Place { keys, last: Last::Cells(rows, vec![f]) });
                                }
                            },
                            _ => return e(format!("write rows and column in one bracket: `{who}[rows, \"column\"] = value`")),
                        },
                    };
                    let Some(f) = column else { unreachable!("every other way returned") };
                    let PathStep::Index(ix) = last else {
                        return e(format!("`{who}.{f}` is a column of numbers or text, which has no `{}`", step_text(last)));
                    };
                    let [ix] = ix.as_slice() else { return e(format!("the column `{who}.{f}` takes one index")) };
                    let rows = sel_to_vec(self.resolve_sel(ix, t.nrows())?);
                    return Ok(Place { keys, last: Last::Cells(rows, vec![f]) });
                }
                (Value::Table(_), _) => return e(format!("`{who}` is a table: a cell holds a number or a text, which has no parts")),
                (Value::Vec(_) | Value::CVec(_) | Value::Mask(_) | Value::Signal(..) | Value::Mat(_) | Value::CMat(_) | Value::Quantity(..), PathStep::Index(_)) => {
                    return e(match last {
                        PathStep::Index(_) => format!("`{who}[...][...] = ...`: write all indices in one bracket, `{who}[row, column] = value`"),
                        PathStep::Field(f) => format!("an element of `{who}` is a number and has no field `{f}`"),
                    })
                }
                (other, step) => return e(format!("`{who}{}`: `{who}` is a {} and has no parts that can be written", step_text(step), other.type_name())),
            };
            who += &match &key {
                Key::Entry(f) | Key::Widget(f) if matches!(step, PathStep::Field(_)) => format!(".{f}"),
                Key::Entry(f) | Key::Widget(f) => format!("[\"{f}\"]"),
                Key::Item(i) => format!("[{i}]"),
            };
            keys.push(key);
            here = next;
        }
        let last = match last {
            PathStep::Field(f) => Last::Field(f.clone()),
            PathStep::Index(ix) => {
                // `end` counts rows, a number is a label: known only here.
                if let (Value::Table(t), [rows, columns]) = (&here, ix.as_slice()) {
                    let (rows, columns) = self.table_cells(&who, t, rows, columns)?;
                    return Ok(Place { keys, last: Last::Cells(rows, columns) });
                }
                let (all, rows, cols) = extent(&here);
                let lens: &[usize] = if ix.len() == 1 { &[all] } else { &[rows, cols] };
                Last::Index(ix.iter().enumerate().map(|(k, i)| self.known_index(i, lens.get(k).copied().unwrap_or(1), kept)).collect::<R<_>>()?)
            }
        };
        Ok(Place { keys, last })
    }

    fn write_at(&mut self, name: &str, keys: &[Key], last: &Last, op: &str, rhs: &Expr) -> R<()> {
        let Some((key, rest)) = keys.split_first() else {
            return match last {
                Last::Field(f) => self.exec_field_assign(name, f, op, rhs),
                Last::Index(ix) => self.exec_index_assign_plain(name, ix, op, rhs, None),
                Last::Cells(rows, columns) => self.write_cells(name, rows, columns, op, rhs),
            };
        };
        if let Key::Widget(f) = key {
            let part = format!("{name}.{f}");
            let v = self.eval(&Expr::Field { value: Box::new(Expr::Name(name.to_string())), name: f.clone() })?;
            self.var_put(&part, v);
            let r = self.write_at(&part, rest, last, op, rhs).and_then(|()| self.exec_field_assign(name, f, "", &Expr::Name(part.clone())));
            self.var_drop(&part);
            return r;
        }
        let Some(mut whole) = self.var_take(name) else { return e(format!("`{name}` is not defined")) };
        let part = match key {
            Key::Item(i) => format!("{name}[{i}]"),
            Key::Entry(f) | Key::Widget(f) => format!("{name}.{f}"),
        };
        let Some(inside) = swap(&mut whole, key, Value::Nothing) else {
            self.var_put(name, whole);
            return e(format!("`{name}` changed while a part of it was written"));
        };
        self.var_put(&part, inside);
        let r = self.write_at(&part, rest, last, op, rhs);
        // An error leaves the part as it was, so it goes back either way.
        if let Some(inside) = self.var_drop(&part) {
            swap(&mut whole, key, inside);
        }
        self.var_put(name, whole);
        r
    }

    /// Forget a name that only this file has given.
    fn var_drop(&mut self, name: &str) -> Option<Value> {
        self.frames.last_mut().and_then(|f| f.remove(name)).or_else(|| self.env.remove(name))
    }
}

/// Put `new` where `key` leads and hand out what was there.
fn swap(whole: &mut Value, key: &Key, new: Value) -> Option<Value> {
    match (whole, key) {
        (Value::List(xs), Key::Item(i)) => Arc::make_mut(xs).get_mut(*i).map(|v| std::mem::replace(v, new)),
        (Value::Record(r), Key::Entry(k)) => Arc::make_mut(r).iter_mut().find(|(f, _)| f == k).map(|(_, v)| std::mem::replace(v, new)),
        (Value::Dict(d), Key::Entry(k)) => {
            let old = d.get(k).cloned()?;
            Arc::make_mut(d).set(k.clone(), new);
            Some(old)
        }
        _ => None,
    }
}
