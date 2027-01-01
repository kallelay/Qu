//! Writing into a value a variable holds: a table column (`T.col = v`), and
//! one entry of a dict or record (`d[key] = v`, `r.field = v`).

use crate::table::{Column, Nums};
use crate::*;

/// The column that `v` describes. `who` starts the error messages. `rows` is
/// the table's row count, which one value is repeated to; `None` for a table
/// that has no columns yet. A list or vector is returned at its own length.
pub(crate) fn value_to_column(who: &str, v: &Value, rows: Option<usize>) -> R<Column> {
    let repeat = || {
        rows.ok_or_else(|| EvalError {
            msg: format!("{who}: the table has no columns yet, so one value has no row count -- give a list of values"),
        })
    };
    Ok(match v {
        Value::Vec(xs) => Column::Num(xs.to_vec().into()),
        Value::Mask(m) => Column::Num(m.as_slice().into()),
        Value::Num(x) => Column::Num(vec![*x; repeat()?].into()),
        Value::Bool(b) => Column::Num(vec![*b; repeat()?].as_slice().into()),
        Value::Str(s) => Column::Str(vec![s.to_string(); repeat()?]),
        Value::Unit(_, tag) | Value::Quantity(_, tag) => {
            return e(unit_ops::refusal(who, tag));
        }
        // A list of numbers is what `map` returns.
        Value::List(items) if !items.is_empty() && items.iter().all(|v| matches!(v, Value::Num(_) | Value::Bool(_))) => {
            let logical = items.iter().all(|v| matches!(v, Value::Bool(_)));
            Column::Num(items.iter().map(|v| v.as_num().unwrap_or(f64::NAN)).collect::<Nums>().as_logical(logical))
        }
        Value::List(items) => {
            let mut strs = Vec::with_capacity(items.len());
            for item in items.iter() {
                let Value::Str(s) = item else {
                    return e(format!(
                        "{who}: list values must all be strings, or all numbers, found {}",
                        item.type_name()
                    ));
                };
                strs.push(s.to_string());
            }
            Column::Str(strs)
        }
        other => return e(format!("{who}: a column holds numbers or text, found {}", other.type_name())),
    })
}

/// The keys of a dict or record, for a message.
pub(crate) fn key_list<'a>(keys: impl Iterator<Item = &'a str>) -> String {
    let mut shown: Vec<&str> = keys.take(21).collect();
    if shown.is_empty() {
        return "no keys".to_string();
    }
    if shown.len() > 20 {
        shown[20] = "...";
    }
    shown.join(", ")
}

impl Interp {
    /// `name.field = rhs` and `name.field <op>= rhs`.
    pub(crate) fn exec_field_assign(&mut self, name: &str, field: &str, op: &str, rhs: &Expr) -> R<()> {
        match self.var_get(name) {
            Some(Value::Table(_)) => self.assign_table_column(name, field, op, rhs),
            Some(form @ Value::Record(_)) if crate::gui::handle_id(form).is_some() => {
                // `status.text = "Ready"` is `status.set(text="Ready")`.
                let form = form.clone();
                let id = crate::gui::handle_id(&form).unwrap_or_default().to_string();
                let v = self.eval(rhs)?;
                let v = if op.is_empty() {
                    v
                } else {
                    let current = self.gui_get(&id, field)?;
                    self.binop(op, current, v)?
                };
                self.gui_call("set", vec![form], vec![(field.to_string(), v)]).map(|_| ())
            }
            Some(Value::Record(_)) => {
                let v = self.eval(rhs)?;
                self.store_entry(name, field.to_string(), op, v)
            }
            Some(Value::Dict(_)) => e(format!(
                "a dict has no fields: write `{name}[\"{field}\"] {op}= value`"
            )),
            None => e(format!("`{name}` is not defined")),
            Some(other) if !op.is_empty() => e(format!(
                "{name}.{field} {op}= ...: `{op}=` works on a table column or a record field, and \
                 `{name}` is a {}",
                other.type_name()
            )),
            Some(target) => {
                let target = target.clone();
                let v = self.eval(rhs)?;
                match target {
                    Value::Artist(a) => artist_set(&mut self.figure, a, field, v),
                    Value::Report(r) => self.report_set(r, field, v),
                    other => e(format!(
                        "cannot set `{field}` on `{name}` ({}): field assignment is for table \
                         columns, record fields, plot handles (what `text`, `annotate`, `vline` \
                         and `hline` return) and report element handles (what `span` and \
                         `element_at` return)",
                        other.type_name()
                    )),
                }
            }
        }
    }

    pub(crate) fn assign_table_column(&mut self, name: &str, field: &str, op: &str, rhs: &Expr) -> R<()> {
        let v = self.eval(rhs)?;
        // Read after `rhs`, which may itself have rewritten `name`.
        let Some(Value::Table(t)) = self.var_get(name) else {
            return e(format!("`{name}` changed type during assignment"));
        };
        let t = t.clone();
        let v = if op.is_empty() {
            v
        } else {
            let current = match t.col(field) {
                Some(Column::Num(xs)) => Value::Vec(Arc::new(xs.to_vec())),
                Some(Column::Str(_)) => {
                    return e(format!(
                        "{name}.{field} {op}= ...: `{field}` is a text column -- write \
                         {name}.{field} = map({name}.{field}, ...)"
                    ))
                }
                None => {
                    return e(format!(
                        "{name}.{field} {op}= ...: table has no column {field} (columns: {})",
                        t.column_names().join(", ")
                    ))
                }
            };
            // Text joined onto a whole vector would be one string, repeated
            // into every row.
            if matches!(v, Value::Str(_) | Value::List(_)) {
                return e(format!(
                    "{name}.{field} {op}= ...: `{field}` is a column of numbers, found {} on the right",
                    v.type_name()
                ));
            }
            self.binop(op, current, v)?
        };
        let who = format!("{name}.{field}");
        let rows = (t.ncols() > 0).then(|| t.nrows());
        let column = value_to_column(&who, &v, rows)?;
        if let Some(n) = rows {
            if column.len() != n {
                return e(format!("{who}: {} values for a table with {n} rows", column.len()));
            }
        }
        // Drop this second reference so the write below copies no column.
        drop(t);
        // Every fallible step is done; take the table out, write, put back.
        match self.var_take(name) {
            Some(Value::Table(mut arc)) => {
                Arc::make_mut(&mut arc).set_column(field, column);
                self.var_put(name, Value::Table(arc));
                Ok(())
            }
            Some(other) => {
                self.var_put(name, other);
                e(format!("`{name}` changed type during assignment"))
            }
            None => e(format!("`{name}` is not defined")),
        }
    }

    /// `d[key] = rhs` / `r["field"] <op>= rhs`. Returns the key written.
    pub(crate) fn exec_entry_assign(&mut self, name: &str, indices: &[Idx], op: &str, rhs: &Expr) -> R<String> {
        let kind = match self.var_get(name) {
            Some(Value::Record(_)) => "record",
            _ => "dict",
        };
        let one_key = || format!("a {kind} takes one key, not a slice or two indices");
        if op == "." {
            return e(format!("`.=` does not work on one {kind} entry: write `{name}[key] = f({name}[key])`"));
        }
        let [Idx::Expr(ex)] = indices else {
            return e(one_key());
        };
        let key = self.eval(ex)?;
        if matches!(key, Value::Vec(_) | Value::List(_) | Value::Mask(_)) {
            return e(one_key());
        }
        let key = collections::dict_key(&key)?;
        let v = self.eval(rhs)?;
        self.store_entry(name, key.clone(), op, v)?;
        Ok(key)
    }

    /// Bind one entry of the dict or record in `name`; `op` reads the old
    /// value first, and a missing one is an error rather than 0.
    fn store_entry(&mut self, name: &str, key: String, op: &str, v: Value) -> R<()> {
        let v = if op.is_empty() {
            v
        } else {
            let (current, have) = match self.var_get(name) {
                Some(Value::Dict(d)) => (d.get(&key).cloned(), key_list(d.iter().map(|(k, _)| k.as_str()))),
                Some(Value::Record(fields)) => (
                    fields.iter().find(|(k, _)| *k == key).map(|(_, v)| v.clone()),
                    key_list(fields.iter().map(|(k, _)| k.as_str())),
                ),
                _ => return e(format!("`{name}` changed type during assignment")),
            };
            let Some(current) = current else {
                // 0 is a start for a sum or a count, not for a product.
                let start = if matches!(op, "+" | "-") {
                    format!("start it with {name}[\"{key}\"] = 0, or use get({name}, \"{key}\", 0) {op} 1")
                } else {
                    format!("write {name}[\"{key}\"] = value first")
                };
                return e(format!("`{name}` has no key \"{key}\" -- it has: {have} ({start})"));
            };
            self.binop(op, current, v)?
        };
        match self.var_take(name) {
            Some(Value::Dict(mut arc)) => {
                Arc::make_mut(&mut arc).set(key, v);
                self.var_put(name, Value::Dict(arc));
                Ok(())
            }
            Some(Value::Record(mut arc)) => {
                let fields = Arc::make_mut(&mut arc);
                match fields.iter_mut().find(|(k, _)| *k == key) {
                    Some(slot) => slot.1 = v,
                    None => fields.push((key, v)),
                }
                self.var_put(name, Value::Record(arc));
                Ok(())
            }
            Some(other) => {
                self.var_put(name, other);
                e(format!("`{name}` changed type during assignment"))
            }
            None => e(format!("`{name}` is not defined")),
        }
    }
}
