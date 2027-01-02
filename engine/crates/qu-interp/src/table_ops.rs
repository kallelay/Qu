//! Work on tables: rows and columns by condition, place or name
//! (`t[t.v > 1]`, `t["v"]`), `sort_by`, `group_by_agg`, `join`, `pivot`,
//! `melt`, `vstack`, `hstack`, `rename`, `unique`, `fillna`, `dropna`.
//!
//! A missing cell is `nan` in a column of numbers and empty text in a column
//! of text. A missing key agrees with no other one when tables are joined and
//! is a group of its own when they are grouped.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use qu_syntax::{Expr, Idx};
use rayon::prelude::*;

use crate::assign_ops::value_to_column;
use crate::table::{Cell, Column, CsvOptions, CsvType, Nums, Table};
use crate::{
    arg_get, collections, display_value, e, fmt_num, mark_all_args_read, mark_arg_read, parse_on_invalid, room_for, sort_descending, style_entry,
    style_str, table_row_record, table_rows_value, truthy, EvalError, EvaluatedIdx, Interp, OnInvalid, Sel, Value, BUILTIN_NAMES, R,
};

/// These are for tables first; `dropna` takes a vector or a list as well.
pub(crate) const NAMES: &[&str] = &["pivot", "melt", "rename", "sort_by", "group_by_agg", "dropna"];

/// These do something else when their first argument is no table.
const FOR_TABLES_TOO: &[&str] = &["join", "vstack", "hstack", "append", "unique", "distinct", "fillna"];

pub(crate) fn takes(f: &str, args: &[Value]) -> bool {
    match args.first() {
        Some(Value::Table(_)) => FOR_TABLES_TOO.contains(&f) || NAMES.contains(&f),
        // `vstack(parts)` with the tables that a loop has read.
        Some(Value::List(l)) if matches!(f, "vstack" | "hstack") => args.len() == 1 && !l.is_empty() && l.iter().all(|v| matches!(v, Value::Table(_))),
        _ => NAMES.contains(&f),
    }
}

pub(crate) fn call(interp: &mut Interp, f: &str, args: &[Value], style: &[(String, Value)]) -> R<Value> {
    if let (Some(Value::List(l)), "vstack" | "hstack") = (args.first(), f) {
        mark_all_args_read();
        return call(interp, f, l, style);
    }
    if let (Some(v @ (Value::Vec(_) | Value::List(_))), "dropna") = (args.first(), f) {
        mark_all_args_read();
        return dropna_of_values(v);
    }
    let Some(Value::Table(t)) = arg_get(args, 0) else {
        return e(match args.first() {
            None => format!("{f} needs a table as its first argument"),
            Some(v) => format!("{f} needs a table as its first argument, found {}", v.type_name()),
        });
    };
    let t = Arc::clone(t);
    let out = match f {
        "sort_by" => sort_by(&t, args, style),
        "group_by_agg" => group_by_agg(interp, &t, args, style),
        "join" => join(interp, &t, args, style),
        "pivot" => pivot(interp, &t, args, style),
        "melt" => melt(&t, args, style),
        "vstack" => vstack(f, tables(f, args)?, matches!(style_entry(style, "fill"), Some((_, Value::Bool(true))))),
        "append" => append(&t, args),
        "hstack" => hstack(tables(f, args)?),
        "rename" => rename(&t, args),
        "unique" | "distinct" => unique(f, &t, args),
        "fillna" => fillna(interp, &t, args),
        "dropna" => dropna(&t, args),
        _ => unreachable!("listed above"),
    }?;
    Ok(Value::Table(Arc::new(out)))
}

fn wrong(msg: String) -> EvalError {
    EvalError { msg }
}

fn made(f: &str, columns: Vec<(String, Column)>) -> R<Table> {
    Table::from_columns(columns).map_err(|msg| wrong(format!("{f}: {}", msg.replace("table: ", ""))))
}

pub(crate) fn column_value(c: &Column) -> Value {
    match c {
        Column::Num(v) if v.is_logical() => Value::Mask(v.iter().map(|x| *x != 0.0).collect()),
        Column::Num(v) => Value::Vec(Arc::new(v.to_vec())),
        Column::Str(v) => Value::List(Arc::new(v.iter().map(|s| Value::Str(s.as_str().into())).collect())),
    }
}

fn cell_of(c: &Column, row: usize) -> Value {
    match c {
        Column::Num(v) if v.is_logical() => Value::Bool(v[row] != 0.0),
        Column::Num(v) => Value::Num(v[row]),
        Column::Str(v) => Value::Str(v[row].as_str().into()),
    }
}

fn is_missing(c: &Column, row: usize) -> bool {
    match c {
        Column::Num(v) => v[row].is_nan(),
        Column::Str(v) => v[row].is_empty(),
    }
}

/// The rows named, `None` as a missing cell.
fn take(c: &Column, rows: &[Option<usize>]) -> Column {
    match c {
        Column::Num(v) => Column::Num(rows.iter().map(|r| r.map_or(f64::NAN, |r| v[r])).collect::<Nums>().as_logical(v.is_logical())),
        Column::Str(v) => Column::Str(rows.iter().map(|r| r.map_or(String::new(), |r| v[r].clone())).collect()),
    }
}

fn some(rows: &[usize]) -> Vec<Option<usize>> {
    rows.iter().map(|r| Some(*r)).collect()
}

fn columns_of(t: &Table) -> impl Iterator<Item = (&str, &Column)> {
    t.column_names().into_iter().map(|n| (n, t.col(n).expect("its own name")))
}

fn take_rows(t: &Table, rows: &[usize]) -> Table {
    let rows = some(rows);
    let out = Table::from_columns(columns_of(t).map(|(n, c)| (n.to_string(), take(c, &rows))).collect()).expect("columns of one length");
    with_index_of(out, t)
}

/// The rows of a part of `t` are looked up as those of `t`.
fn with_index_of(out: Table, t: &Table) -> Table {
    match t.index_col_name().filter(|n| out.col(n).is_some()) {
        Some(n) => out.index_by(n).expect("the column is there"),
        None => out,
    }
}

/// `"a"`, `("a", "b")` or `["a", "b"]`.
fn names(f: &str, what: &str, v: &Value) -> R<Vec<String>> {
    match v {
        Value::Str(s) => Ok(vec![s.to_string()]),
        Value::List(l) if l.iter().all(|v| matches!(v, Value::Str(_))) => Ok(l.iter().map(display_value).collect()),
        Value::Vec(v) if v.is_empty() => Ok(Vec::new()),
        other => e(format!("{f}: {what} is the name of a column, or a list of names, found {}", other.type_name())),
    }
}

fn column<'a>(f: &str, t: &'a Table, name: &str) -> R<&'a Column> {
    t.col(name).ok_or_else(|| {
        let same = t.column_names().into_iter().find(|n| n.trim().eq_ignore_ascii_case(name.trim()));
        let have = t.column_names();
        let shown = if have.len() > 20 { format!("{}, ...", have[..20].join(", ")) } else { have.join(", ") };
        wrong(match same {
            Some(n) => format!("{f}: the table has no column `{name}`, but it has `{n}`"),
            None => format!("{f}: the table has no column `{name}` (columns: {shown})"),
        })
    })
}

fn columns_named<'a>(f: &str, t: &'a Table, names: &[String]) -> R<Vec<&'a Column>> {
    names.iter().map(|n| column(f, t, n)).collect()
}

/// Names from argument `start` on, one by one or as a list.
pub(crate) fn names_from(f: &str, args: &[Value], start: usize) -> R<Vec<String>> {
    let mut out = Vec::new();
    for i in start..args.len() {
        if let Some(v) = arg_get(args, i) {
            out.extend(names(f, "an argument", v)?);
        }
    }
    Ok(out)
}

// ---- keys ----

/// A number for each row: rows that agree in every column have the same one,
/// counted in the order in which they appear. A column may come in parts, one
/// after the other, as those of the two tables of a join do.
struct Agreeing {
    of_row: Vec<usize>,
    /// The first row of each number.
    first: Vec<usize>,
}

fn agreeing(columns: &[Vec<&Column>], rows: usize) -> Agreeing {
    let mut of_row = vec![0usize; rows];
    let mut kinds = 1;
    for (k, parts) in columns.iter().enumerate() {
        let mut here = Vec::with_capacity(rows);
        let (mut numbers, mut texts): (HashMap<u64, usize>, HashMap<&str, usize>) = Default::default();
        for part in parts {
            match part {
                Column::Num(v) => here.extend(v.iter().map(|x| {
                    // 0 and -0 agree, and so do all missing values.
                    let bits = if x.is_nan() { f64::NAN.to_bits() } else { (x + 0.0).to_bits() };
                    let next = numbers.len();
                    *numbers.entry(bits).or_insert(next)
                })),
                Column::Str(v) => here.extend(v.iter().map(|x| {
                    let next = texts.len();
                    *texts.entry(x.as_str()).or_insert(next)
                })),
            }
        }
        if k == 0 {
            of_row = here;
            kinds = numbers.len().max(texts.len());
        } else {
            let mut both: HashMap<(usize, usize), usize> = HashMap::with_capacity(kinds);
            for (a, b) in of_row.iter_mut().zip(here) {
                let next = both.len();
                *a = *both.entry((*a, b)).or_insert(next);
            }
            kinds = both.len();
        }
    }
    let mut first = vec![usize::MAX; if rows == 0 { 0 } else { kinds }];
    for (row, k) in of_row.iter().enumerate() {
        first[*k] = first[*k].min(row);
    }
    Agreeing { of_row, first }
}

/// Numbers rising, text as it sorts, missing cells last whichever way.
fn compare(c: &Column, a: usize, b: usize, descending: bool) -> Ordering {
    match (is_missing(c, a), is_missing(c, b)) {
        (true, true) => return Ordering::Equal,
        (true, false) => return Ordering::Greater,
        (false, true) => return Ordering::Less,
        _ => {}
    }
    let order = match c {
        Column::Num(v) => (v[a] + 0.0).total_cmp(&(v[b] + 0.0)),
        Column::Str(v) => v[a].cmp(&v[b]),
    };
    if descending {
        order.reverse()
    } else {
        order
    }
}

// ---- sort, unique, missing ----

fn sort_by(t: &Table, args: &[Value], style: &[(String, Value)]) -> R<Table> {
    const F: &str = "sort_by";
    let Some(by) = arg_get(args, 1) else {
        return e("sort_by(table, \"col\", [descending]) needs the name of a column");
    };
    let by = names(F, "the second argument", by)?;
    let columns = columns_named(F, t, &by)?;
    // One direction for all columns, or one for each.
    let several = |v: Option<&Value>| match v {
        Some(Value::Mask(m)) => Some(m.clone()),
        Some(Value::Vec(v)) if v.iter().all(|x| *x == 0.0 || *x == 1.0) => Some(v.iter().map(|x| *x == 1.0).collect()),
        Some(Value::List(l)) if l.iter().all(|v| matches!(v, Value::Bool(_))) => Some(l.iter().map(|v| matches!(v, Value::Bool(true))).collect()),
        _ => None,
    };
    let given = several(args.get(2)).map(|v| {
        mark_arg_read(2);
        v
    });
    let directions = match given.or_else(|| several(style_entry(style, "descending").map(|(_, v)| v))) {
        Some(d) if d.len() == by.len() => d,
        Some(d) => return e(format!("sort_by: {} direction{} for {} column{} -- `descending=true` is for all, a list has one for each", d.len(), if d.len() == 1 { "" } else { "s" }, by.len(), if by.len() == 1 { "" } else { "s" })),
        None => vec![sort_descending(F, args, 2, style)?; by.len()],
    };
    let mut rows: Vec<usize> = (0..t.nrows()).collect();
    rows.par_sort_by(|&a, &b| {
        columns.iter().zip(&directions).map(|(c, down)| compare(c, a, b, *down)).find(|o| *o != Ordering::Equal).unwrap_or(Ordering::Equal)
    });
    Ok(take_rows(t, &rows))
}

fn unique(f: &str, t: &Table, args: &[Value]) -> R<Table> {
    let by = names_from(f, args, 1)?;
    let columns: Vec<&Column> = if by.is_empty() { columns_of(t).map(|(_, c)| c).collect() } else { columns_named(f, t, &by)? };
    let mut rows = agreeing(&columns.iter().map(|c| vec![*c]).collect::<Vec<_>>(), t.nrows()).first;
    // As for vectors: `unique` sorts, `distinct` keeps the order.
    if f == "unique" {
        rows.sort_by(|&a, &b| columns.iter().map(|c| compare(c, a, b, false)).find(|o| *o != Ordering::Equal).unwrap_or(Ordering::Equal));
    }
    Ok(take_rows(t, &rows))
}

fn dropna(t: &Table, args: &[Value]) -> R<Table> {
    let by = names_from("dropna", args, 1)?;
    let columns: Vec<&Column> = if by.is_empty() { columns_of(t).map(|(_, c)| c).collect() } else { columns_named("dropna", t, &by)? };
    let rows: Vec<usize> = (0..t.nrows()).filter(|r| !columns.iter().any(|c| is_missing(c, *r))).collect();
    Ok(take_rows(t, &rows))
}

/// `dropna` of a vector or a list.
fn dropna_of_values(v: &Value) -> R<Value> {
    Ok(match v {
        Value::Vec(x) => Value::Vec(Arc::new(x.iter().copied().filter(|x| !x.is_nan()).collect())),
        Value::List(l) => {
            let gone = |v: &Value| matches!(v, Value::Str(s) if s.is_empty()) || matches!(v, Value::Num(x) if x.is_nan()) || matches!(v, Value::Nothing);
            Value::List(Arc::new(l.iter().filter(|v| !gone(v)).cloned().collect()))
        }
        other => return e(format!("dropna takes a table, a vector or a list, found {}", other.type_name())),
    })
}

fn fillna(interp: &mut Interp, t: &Table, args: &[Value]) -> R<Table> {
    const F: &str = "fillna";
    let Some(with) = arg_get(args, 1) else {
        return e("fillna(t, value) needs a value -- one for all columns, or a record: `fillna(t, {v = 0, name = \"?\"})`");
    };
    let fill = |name: &str, c: &Column, with: &Value| -> R<Column> {
        match (c, with) {
            (Column::Num(v), Value::Num(_)) if !v.iter().any(|x| x.is_nan()) => Ok(c.clone()),
            (Column::Num(v), Value::Num(x)) => Ok(Column::Num(v.iter().map(|v| if v.is_nan() { *x } else { *v }).collect())),
            (Column::Str(v), Value::Str(x)) => Ok(Column::Str(v.iter().map(|v| if v.is_empty() { x.to_string() } else { v.clone() }).collect())),
            (Column::Num(_), other) => e(format!("fillna: column `{name}` holds numbers, the value is a {}", other.type_name())),
            (Column::Str(_), other) => e(format!("fillna: column `{name}` holds text, the value is a {}", other.type_name())),
        }
    };
    let columns = match pairs_of(with) {
        Some(pairs) => {
            for (name, _) in &pairs {
                column(F, t, name)?;
            }
            columns_of(t)
                .map(|(n, c)| Ok((n.to_string(), pairs.iter().find(|(k, _)| k == n).map_or_else(|| Ok(c.clone()), |(_, v)| fill(n, c, v))?)))
                .collect::<R<Vec<_>>>()?
        }
        // One value is for the columns of its kind.
        None => {
            let fits = |c: &Column| matches!((c, with), (Column::Num(_), Value::Num(_)) | (Column::Str(_), Value::Str(_)));
            let kind = matches!(with, Value::Num(_) | Value::Str(_));
            let gaps = |own: bool| columns_of(t).filter(|(_, c)| fits(c) == own && (0..t.nrows()).any(|r| is_missing(c, r))).map(|(n, _)| n).collect::<Vec<_>>();
            if kind && gaps(true).is_empty() && !gaps(false).is_empty() {
                let (holds, given) = if matches!(with, Value::Num(_)) { ("text", "a number") } else { ("numbers", "text") };
                let msg = format!("fillna: nothing filled -- cells are missing in `{}`, which holds {holds}, and the value is {given}", gaps(false).join("`, `"));
                interp.warn_once("fillna kind", &msg);
            }
            columns_of(t).map(|(n, c)| Ok((n.to_string(), if fits(c) || !kind { fill(n, c, with)? } else { c.clone() }))).collect::<R<Vec<_>>>()?
        }
    };
    Ok(with_index_of(made(F, columns)?, t))
}

/// The table in a CSV text, with the options of `read_csv`.
pub(crate) fn from_csv(interp: &mut Interp, f: &str, text: &str, style: &[(String, Value)]) -> R<Value> {
    let mut options = CsvOptions::default();
    if let Some((_, v)) = style_entry(style, "headers") {
        options.headers = truthy(v);
    }
    for (key, slot) in [("sep", &mut options.sep), ("decimal", &mut options.decimal), ("comment", &mut options.comment)] {
        if let Some(text) = style_str(style, key) {
            *slot = text;
        }
    }
    let kind = |v: &Value| match v {
        Value::Str(name) => CsvType::named(name).map_err(|m| EvalError { msg: format!("{f}: {m}") }),
        _ => e(format!("{f}: types= takes \"text\", or a record with a type for each column that needs one: {{id = \"text\"}}")),
    };
    if let Some((_, v)) = style_entry(style, "types") {
        match pairs_of(v) {
            Some(pairs) => options.types = pairs.iter().map(|(name, v)| Ok((name.clone(), kind(v)?))).collect::<R<_>>()?,
            None => options.every = kind(v)?,
        }
    }
    let (table, lost) = Table::from_csv_with(text, &options).map_err(|m| EvalError { msg: format!("{f}: {}", m.trim_start_matches("read_csv: ")) })?;
    if let Some(note) = lost_digits(f, &lost) {
        // One file is not the other, but a hundred files are one note too many.
        let key = |n: usize| format!("{f} digits {} {n}", lost[0].0);
        if let Some(n) = (1..=3).find(|n| !interp.warned_deprecated.contains(&key(*n))) {
            let last = if n == 3 { " (no more notes about this column)" } else { "" };
            interp.warn_once(&key(n), &format!("{f}: {note}{last}"));
        }
    }
    Ok(Value::Table(Arc::new(table)))
}

/// A text as it is written in a program.
fn in_code(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '\\' | '"' => out.extend(['\\', c]),
            '{' | '}' => out.extend([c, c]),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// What to say when `007` has become 7.
pub(crate) fn lost_digits(f: &str, lost: &[(String, String)]) -> Option<String> {
    let (name, cell) = lost.first()?;
    let others = match lost.len() {
        1 => String::new(),
        n => format!(" (and {} more column{})", n - 1, if n == 2 { "" } else { "s" }),
    };
    let now = fmt_num(cell.parse().unwrap_or(f64::NAN));
    // A name that cannot stand in a record, as `cell id`, goes into a dict.
    let word = name.chars().all(|c| c.is_alphanumeric() || c == '_') && qu_syntax::parse(&format!("{{{name} = 1}}")).is_ok();
    let types = if word { format!("{{{name} = \"text\"}}") } else { format!("dict([{}], [\"text\"])", in_code(name)) };
    Some(format!("the column `{name}` holds numbers, so `{cell}` became {now}{others}; {f}(..., types={types}) keeps it as it is written"))
}

/// The entries of a record or dict.
fn pairs_of(v: &Value) -> Option<Vec<(String, Value)>> {
    match v {
        Value::Record(r) => Some(r.iter().cloned().collect()),
        Value::Dict(d) => Some(d.iter().map(|(k, v)| (k.to_string(), v.clone())).collect()),
        _ => None,
    }
}

fn rename(t: &Table, args: &[Value]) -> R<Table> {
    const F: &str = "rename";
    let pairs: Vec<(String, String)> = match (arg_get(args, 1), arg_get(args, 2)) {
        (Some(Value::Str(old)), Some(Value::Str(new))) => vec![(old.to_string(), new.to_string())],
        (Some(v), None) if pairs_of(v).is_some() => {
            let text = |v: &Value| match v {
                Value::Str(s) => Ok(s.to_string()),
                other => e(format!("rename: a new name is text, found {}", other.type_name())),
            };
            pairs_of(v).unwrap_or_default().into_iter().map(|(k, v)| Ok((k, text(&v)?))).collect::<R<_>>()?
        }
        _ => return e("rename(t, \"old\", \"new\"), or several at once: `rename(t, {old = \"new\", v = \"voltage\"})`"),
    };
    for (old, _) in &pairs {
        column(F, t, old)?;
    }
    let to = |n: &str| pairs.iter().find(|(old, _)| old == n).map_or(n.to_string(), |(_, new)| new.clone());
    let columns: Vec<(String, Column)> = columns_of(t).map(|(n, c)| (to(n), c.clone())).collect();
    no_twins(F, &columns)?;
    let out = made(F, columns)?;
    Ok(match t.index_col_name() {
        Some(n) => out.index_by(&to(n)).unwrap_or(out),
        None => out,
    })
}

fn no_twins(f: &str, columns: &[(String, Column)]) -> R<()> {
    let mut seen = HashSet::new();
    match columns.iter().find(|(n, _)| !seen.insert(n.as_str())) {
        Some((n, _)) => e(format!("{f}: there would be two columns `{n}` -- `rename` one of them first")),
        None => Ok(()),
    }
}

// ---- several tables ----

fn tables<'a>(f: &str, args: &'a [Value]) -> R<Vec<&'a Table>> {
    mark_all_args_read();
    args.iter()
        .map(|v| match v {
            Value::Table(t) => Ok(t.as_ref()),
            other => e(format!("{f}: one argument is a table, another one a {}", other.type_name())),
        })
        .collect()
}

/// Rows below rows, the columns matched by name.
pub(crate) fn vstack(f: &str, tables: Vec<&Table>, fill: bool) -> R<Table> {
    // An empty table without columns takes no side, so that a loop can start
    // from it.
    let tables: Vec<&Table> = tables.into_iter().filter(|t| t.ncols() > 0).collect();
    let Some(first) = tables.first() else { return Ok(Table::default()) };
    let mut order: Vec<&str> = Vec::new();
    for t in &tables {
        for n in t.column_names() {
            if !order.contains(&n) {
                order.push(n);
            }
        }
    }
    let mut columns = Vec::with_capacity(order.len());
    for name in order {
        let parts: Vec<Option<&Column>> = tables.iter().map(|t| t.col(name)).collect();
        if let Some(without) = parts.iter().position(Option::is_none).filter(|_| !fill) {
            let have = tables[without].column_names().join(", ");
            return e(format!("{f}: table {} has no column `{name}` (columns: {have}) -- `vstack(a, b, fill=true)` leaves its cells empty", without + 1));
        }
        let text = parts.iter().flatten().any(|c| matches!(c, Column::Str(_)));
        let number = parts.iter().flatten().any(|c| matches!(c, Column::Num(v) if !v.iter().all(|x| x.is_nan())));
        if text && number {
            return e(format!("{f}: column `{name}` holds numbers in one table and text in another"));
        }
        let rows = |i: usize| tables[i].nrows();
        columns.push((
            name.to_string(),
            if text {
                Column::Str(parts.iter().enumerate().flat_map(|(i, c)| match c {
                    Some(Column::Str(v)) => v.clone(),
                    _ => vec![String::new(); rows(i)],
                }).collect())
            } else {
                let logical = parts.iter().all(|c| matches!(c, Some(Column::Num(v)) if v.is_logical() || v.is_empty()));
                let all = parts.iter().enumerate().flat_map(|(i, c)| match c {
                    Some(Column::Num(v)) => v.to_vec(),
                    _ => vec![f64::NAN; rows(i)],
                });
                Column::Num(all.collect::<Nums>().as_logical(logical))
            },
        ));
    }
    Ok(with_index_of(made(f, columns)?, first))
}

/// `append(t, row)` with a record, `append(t, u)` with another table.
fn append(t: &Table, args: &[Value]) -> R<Table> {
    match arg_get(args, 1) {
        Some(Value::Table(u)) => vstack("append", vec![t, u], false),
        Some(row) if pairs_of(row).is_some() => {
            let one = from_records("append", &[row.clone()])?;
            if t.ncols() == 0 {
                return Ok(one);
            }
            if let Some(n) = one.column_names().into_iter().find(|n| t.col(n).is_none()) {
                column("append", t, n)?;
            }
            vstack("append", vec![t, &one], false).map_err(|_| {
                let gone: Vec<&str> = t.column_names().into_iter().filter(|n| one.col(n).is_none()).collect();
                wrong(match gone.first() {
                    Some(n) => format!("append: the row has no `{n}` (the table has {})", t.column_names().join(", ")),
                    None => {
                        let text = |t: &Table, n: &str| matches!(t.col(n), Some(Column::Str(_)));
                        let n = t.column_names().into_iter().find(|n| text(t, n) != text(&one, n)).unwrap_or_default();
                        let (row, all) = if text(&one, n) { ("text", "numbers") } else { ("a number", "text") };
                        format!("append: `{n}` is {row} in the row, and the column holds {all}")
                    }
                })
            })
        }
        Some(other) => e(format!("append: a table takes a row as a record, `append(t, {{a = 1, b = 2}})`, or another table, found {}", other.type_name())),
        None => e("append(t, row) needs a row, `append(t, {a = 1, b = 2})`, or another table"),
    }
}

fn hstack(tables: Vec<&Table>) -> R<Table> {
    let first = tables[0];
    if let Some(other) = tables.iter().find(|t| t.nrows() != first.nrows()) {
        return e(format!("hstack: one table has {} rows, another one {} -- `join(a, b, \"key\")` brings rows together by a key", first.nrows(), other.nrows()));
    }
    let columns: Vec<(String, Column)> = tables.iter().flat_map(|t| columns_of(t).map(|(n, c)| (n.to_string(), c.clone()))).collect();
    no_twins("hstack", &columns)?;
    Ok(with_index_of(made("hstack", columns)?, first))
}

/// `table([{a = 1, b = "x"}, {a = 2, b = "y"}])`: a row for each record. A
/// field that a record does not have is a missing cell.
pub(crate) fn from_records(f: &str, records: &[Value]) -> R<Table> {
    let rows: Vec<Vec<(String, Value)>> = records
        .iter()
        .enumerate()
        .map(|(i, r)| pairs_of(r).ok_or_else(|| wrong(format!("{f}: row {i} is a {}, the others are records", r.type_name()))))
        .collect::<R<_>>()?;
    let mut order: Vec<&str> = Vec::new();
    let mut known: HashSet<&str> = HashSet::new();
    for (n, _) in rows.iter().flatten() {
        if known.insert(n) {
            order.push(n);
        }
    }
    let mut columns = Vec::with_capacity(order.len());
    for name in order {
        let cells: Vec<Option<&Value>> = rows.iter().map(|r| r.iter().find(|(n, _)| n == name).map(|(_, v)| v)).collect();
        let text = cells.iter().flatten().any(|v| matches!(v, Value::Str(_)));
        let cell = |i: usize, v: &Value| -> R<f64> {
            match v {
                Value::Num(x) => Ok(*x),
                Value::Bool(b) => Ok(*b as u8 as f64),
                Value::Nothing => Ok(f64::NAN),
                other => e(format!("{f}: `{name}` in row {i} is a {}, a cell holds a number or text", other.type_name())),
            }
        };
        columns.push((
            name.to_string(),
            if text {
                let texts = cells.iter().enumerate().map(|(i, v)| match v {
                    None | Some(Value::Nothing) => Ok(String::new()),
                    Some(Value::Str(s)) => Ok(s.to_string()),
                    Some(other) => e(format!("{f}: `{name}` is text in one row and a {} in row {i}", other.type_name())),
                });
                Column::Str(texts.collect::<R<_>>()?)
            } else {
                let logical = cells.iter().all(|v| matches!(v, Some(Value::Bool(_))));
                Column::Num(cells.iter().enumerate().map(|(i, v)| v.map_or(Ok(f64::NAN), |v| cell(i, v))).collect::<R<Nums>>()?.as_logical(logical))
            },
        ));
    }
    made(f, columns)
}

/// `table(M, ("a", "b"))`: the columns of a matrix, `col1`, `col2` without names.
pub(crate) fn from_matrix(f: &str, m: &qu_core::matrix::Matrix, given: Option<&Value>) -> R<Table> {
    let given = given.map(|v| names(f, "the second argument", v)).transpose()?;
    if let Some(n) = given.as_ref().filter(|n| n.len() != m.cols()) {
        return e(format!("{f}: {} names for a matrix with {} columns", n.len(), m.cols()));
    }
    let rows = m.rows();
    let columns: Vec<(String, Column)> = (0..m.cols())
        .map(|c| (given.as_ref().map_or_else(|| format!("col{}", c + 1), |n| n[c].clone()), Column::Num(m.as_slice()[c * rows..(c + 1) * rows].to_vec().into())))
        .collect();
    no_twins(f, &columns)?;
    made(f, columns)
}

// ---- join ----

/// `join(a, b, "id", [how="inner"])`: the rows of two tables that agree.
fn join(interp: &mut Interp, a: &Table, args: &[Value], style: &[(String, Value)]) -> R<Table> {
    const F: &str = "join";
    let b = match arg_get(args, 1) {
        Some(Value::Table(b)) => Arc::clone(b),
        Some(other) => return e(format!("join(a, b, \"key\") takes two tables, the second one is a {}", other.type_name())),
        None => return e("join(a, b, \"key\") needs a second table"),
    };
    let on = arg_get(args, 2).or_else(|| style_entry(style, "on").map(|(_, v)| v));
    let side = |key: &str| style_entry(style, key).map(|(_, v)| names(F, &format!("{key}="), v)).transpose();
    let (left_on, right_on) = (side("left_on")?, side("right_on")?);
    let (ka, kb) = match (on, left_on, right_on) {
        (Some(on), None, None) => {
            let on = names(F, "the key", on)?;
            (on.clone(), on)
        }
        (None, Some(l), Some(r)) if l.len() == r.len() => (l, r),
        (None, Some(l), Some(r)) => return e(format!("join: left_on= has {} names, right_on= has {}", l.len(), r.len())),
        (None, None, None) => {
            let both: Vec<String> = a.column_names().into_iter().filter(|n| b.col(n).is_some()).map(String::from).collect();
            if both.is_empty() {
                return e(format!(
                    "join: the tables have no column in common ({}; {}) -- `left_on=\"id\", right_on=\"number\"` names one of each",
                    a.column_names().join(", "),
                    b.column_names().join(", ")
                ));
            }
            (both.clone(), both)
        }
        _ => return e("join: the key is given once, `join(a, b, \"id\")`, or for each table: `left_on=\"id\", right_on=\"number\"`"),
    };
    if ka.is_empty() {
        return e("join: the list of keys is empty");
    }
    let how = match arg_get(args, 3).or_else(|| style_entry(style, "how").map(|(_, v)| v)) {
        None => "inner".to_string(),
        Some(Value::Str(s)) => s.to_string(),
        Some(other) => return e(format!("join: how= is \"inner\", \"left\", \"right\", \"outer\" or \"anti\", found {}", other.type_name())),
    };
    if !["inner", "left", "right", "outer", "anti"].contains(&how.as_str()) {
        return e(format!("join: how=\"{how}\" is not known -- \"inner\" (rows with a partner), \"left\", \"right\" or \"outer\" (all rows of that table, or of both), \"anti\" (rows without a partner)"));
    }
    let suffix = style_str(style, "suffix").unwrap_or_else(|| "_right".to_string());
    let (ca, cb) = (columns_named(F, a, &ka)?, columns_named(F, &b, &kb)?);
    for ((x, y), (n, m)) in ca.iter().zip(&cb).zip(ka.iter().zip(&kb)) {
        if matches!((x, y), (Column::Num(_), Column::Str(_)) | (Column::Str(_), Column::Num(_))) {
            let kind = |c: &Column| if matches!(c, Column::Num(_)) { "numbers" } else { "text" };
            return e(format!("join: `{n}` holds {} in the first table, `{m}` {} in the second, so no row can agree", kind(x), kind(y)));
        }
    }
    let (na, nb) = (a.nrows(), b.nrows());
    let kinds = agreeing(&ca.iter().zip(&cb).map(|(x, y)| vec![*x, *y]).collect::<Vec<_>>(), na + nb);
    let whole = |columns: &[&Column], row: usize| !columns.iter().any(|c| is_missing(c, row));
    let mut in_a: Vec<Vec<usize>> = vec![Vec::new(); kinds.first.len()];
    let mut in_b = in_a.clone();
    (0..na).filter(|r| whole(&ca, *r)).for_each(|r| in_a[kinds.of_row[r]].push(r));
    (0..nb).filter(|r| whole(&cb, *r)).for_each(|r| in_b[kinds.of_row[na + r]].push(r));
    let partners = |r: usize| if whole(&ca, r) { in_b[kinds.of_row[r]].as_slice() } else { &[] };
    if how == "anti" {
        return Ok(take_rows(a, &(0..na).filter(|r| partners(*r).is_empty()).collect::<Vec<_>>()));
    }
    let pairs: usize = in_a.iter().zip(&in_b).map(|(x, y)| x.len() * y.len()).sum();
    room_for(F, pairs, a.ncols() + b.ncols())?;
    let (mut left, mut right) = (Vec::with_capacity(pairs), Vec::with_capacity(pairs));
    if how == "right" {
        for r in 0..nb {
            let own = if whole(&cb, r) { in_a[kinds.of_row[na + r]].as_slice() } else { &[] };
            left.extend(own.iter().map(|l| Some(*l)));
            if own.is_empty() {
                left.push(None);
            }
            right.resize(left.len(), Some(r));
        }
    } else {
        for l in 0..na {
            let own = partners(l);
            right.extend(own.iter().map(|r| Some(*r)));
            if own.is_empty() && how != "inner" {
                right.push(None);
            }
            left.resize(right.len(), Some(l));
        }
        if how == "outer" {
            let alone = (0..nb).filter(|r| !whole(&cb, *r) || in_a[kinds.of_row[na + r]].is_empty()).map(Some);
            right.extend(alone);
            left.resize(right.len(), None);
        }
    }
    let several = in_a.iter().zip(&in_b).filter(|(x, y)| x.len() > 1 && y.len() > 1).count();
    if several > 0 {
        let msg = format!("join: {several} value{} of `{}` occur{} more than once in both tables, so every pair of their rows is in the result ({} rows from {na} and {nb})", if several == 1 { "" } else { "s" }, ka.join(", "), if several == 1 { "s" } else { "" }, left.len());
        interp.warn_once(&format!("join-many-{}", ka.join(",")), &msg);
    } else if pairs == 0 && na > 0 && nb > 0 {
        let show = |c: &Column| (0..c.len().min(3)).map(|r| match cell_of(c, r) {
            Value::Str(s) => format!("\"{s}\""),
            v => display_value(&v),
        }).collect::<Vec<_>>().join(", ");
        interp.warn_once(&format!("join-none-{}", ka.join(",")), &format!("join: no row of the two tables agrees in `{}` -- `{}` begins with {} in the first one, `{}` with {} in the second", ka.join(", "), ka[0], show(ca[0]), kb[0], show(cb[0])));
    }
    let mut columns: Vec<(String, Column)> = Vec::with_capacity(a.ncols() + b.ncols());
    for (n, c) in columns_of(a) {
        let mut out = take(c, &left);
        // A row that is only in the second table has its key from there.
        if let Some(k) = ka.iter().position(|k| k == n) {
            let other = take(cb[k], &right);
            for (i, _) in left.iter().enumerate().filter(|(_, l)| l.is_none()) {
                match (&mut out, &other) {
                    (Column::Num(x), Column::Num(y)) => x[i] = y[i],
                    (Column::Str(x), Column::Str(y)) => x[i] = y[i].clone(),
                    _ => unreachable!("compared above"),
                }
            }
        }
        columns.push((n.to_string(), out));
    }
    for (n, c) in columns_of(&b).filter(|(n, _)| !kb.iter().any(|k| k == n)) {
        let name = if a.col(n).is_some() { format!("{n}{suffix}") } else { n.to_string() };
        columns.push((name, take(c, &right)));
    }
    no_twins(F, &columns)?;
    Ok(with_index_of(made(F, columns)?, a))
}

// ---- groups ----

/// How the values of a group become one.
#[derive(Clone)]
enum Agg {
    Known(&'static str),
    /// The name to call, and the one to show.
    Own(String, String),
}

const KNOWN: &[&str] = &["mean", "sum", "count", "min", "max", "std", "var", "median", "first", "last", "nunique"];

fn agg_of(interp: &mut Interp, f: &str, v: &Value) -> R<Agg> {
    let known = |n: &str| KNOWN.iter().find(|k| **k == n).map(|k| Agg::Known(k));
    match v {
        Value::Str(s) => {
            if let Some(k) = known(s).filter(|_| !interp.has_user_fn(s)) {
                return Ok(k);
            }
            if interp.has_user_fn(s) || BUILTIN_NAMES.contains(&s.as_str()) {
                return Ok(Agg::Own(s.to_string(), s.to_string()));
            }
            e(format!("{f}: \"{s}\" is not known -- {}, or a function of the values of a group", KNOWN.iter().map(|k| format!("\"{k}\"")).collect::<Vec<_>>().join(", ")))
        }
        Value::Func(own) => {
            let named = Value::Func(interp.register_callable(own));
            let name = collections::callable_arg(interp, &[named], 0, f, "called")?;
            if let Some(k) = known(&name).filter(|_| !interp.has_user_fn(&name)) {
                return Ok(k);
            }
            let shown = if name.starts_with('<') { "f".to_string() } else { name.clone() };
            Ok(Agg::Own(name, shown))
        }
        other => e(format!("{f}: how to put the values of a group together is a name such as \"mean\", or a function, found {}", other.type_name())),
    }
}

impl Agg {
    fn shown(&self) -> &str {
        match self {
            Agg::Known(k) => k,
            Agg::Own(_, shown) => shown,
        }
    }

    /// One value from the rows of a group.
    fn of(&self, interp: &mut Interp, f: &str, name: &str, c: &Column, rows: &[usize], style: &[(String, Value)]) -> R<Value> {
        let sum = |x: &[f64]| x.iter().sum::<f64>();
        let mut kept = Vec::new();
        let rows = match (self, parse_on_invalid(f, style)?, c) {
            (Agg::Known("count" | "nunique"), ..) | (_, OnInvalid::Propagate, _) => rows,
            (_, OnInvalid::Ignore, Column::Num(v)) => {
                kept.extend(rows.iter().copied().filter(|r| v[*r].is_finite()));
                &kept
            }
            (_, OnInvalid::Ignore, Column::Str(_)) => {
                kept.extend(rows.iter().copied().filter(|r| !is_missing(c, *r)));
                &kept
            }
            (_, OnInvalid::Error, _) => match (rows.iter().find(|r| is_missing(c, **r)), c) {
                (Some(r), _) => return e(format!("{f}: column `{name}` has a missing value in row {r}, and on_invalid=\"error\" says to stop")),
                (None, Column::Num(v)) => match rows.iter().find(|r| v[**r].is_infinite()) {
                    Some(r) => return e(format!("{f}: column `{name}` is {} in row {r}, and on_invalid=\"error\" says to stop", v[*r])),
                    None => rows,
                },
                _ => rows,
            },
        };
        match self {
            Agg::Known("count") => Ok(Value::Num(rows.iter().filter(|r| !is_missing(c, **r)).count() as f64)),
            Agg::Known("nunique") => {
                let part = take(c, &some(&rows.iter().copied().filter(|r| !is_missing(c, *r)).collect::<Vec<_>>()));
                Ok(Value::Num(agreeing(&[vec![&part]], part.len()).first.len() as f64))
            }
            Agg::Known(k @ ("first" | "last")) => Ok(match (if *k == "first" { rows.first() } else { rows.last() }, c) {
                (Some(r), _) => cell_of(c, *r),
                (None, Column::Num(_)) => Value::Num(f64::NAN),
                (None, Column::Str(_)) => Value::Str("".into()),
            }),
            Agg::Known(k) => {
                let Column::Num(v) = c else {
                    return e(format!("{f}: column `{name}` holds text, and \"{k}\" needs numbers -- \"count\", \"nunique\", \"first\" and \"last\" take text"));
                };
                let x: Vec<f64> = rows.iter().map(|r| v[*r]).collect();
                let n = x.len() as f64;
                if x.is_empty() {
                    return Ok(Value::Num(if *k == "sum" { 0.0 } else { f64::NAN }));
                }
                let gone = x.iter().any(|x| x.is_nan());
                let var = || {
                    let mid = sum(&x) / n;
                    if n < 2.0 { x[0] - x[0] } else { x.iter().map(|x| (x - mid).powi(2)).sum::<f64>() / (n - 1.0) }
                };
                Ok(Value::Num(match *k {
                    "sum" => sum(&x),
                    "mean" => sum(&x) / n,
                    _ if gone => f64::NAN,
                    "var" => var(),
                    "std" => var().sqrt(),
                    "min" => x.iter().copied().fold(f64::INFINITY, f64::min),
                    "max" => x.iter().copied().fold(f64::NEG_INFINITY, f64::max),
                    _ => {
                        let mut x = x.clone();
                        x.sort_by(f64::total_cmp);
                        0.5 * (x[(x.len() - 1) / 2] + x[x.len() / 2])
                    }
                }))
            }
            Agg::Own(call, shown) => {
                let part = column_value(&take(c, &some(rows)));
                let got = interp.apply(call, vec![part], Vec::new())?;
                match got {
                    Value::Num(_) | Value::Str(_) => Ok(got),
                    Value::Bool(b) => Ok(Value::Num(b as u8 as f64)),
                    other => e(format!("{f}: `{shown}` must give one number or text for the values of a group, found {}", other.type_name())),
                }
            }
        }
    }
}

fn quoted(v: &Value) -> String {
    match v {
        Value::Str(s) => format!("\"{s}\""),
        v => display_value(v),
    }
}

/// The column of one value for each group.
fn cells_to_column(f: &str, name: &str, cells: Vec<Value>) -> R<Column> {
    if cells.is_empty() {
        return Ok(Column::Num(Vec::new().into()));
    }
    value_to_column(&format!("{f}: `{name}`"), &Value::List(Arc::new(cells)), None)
}

struct Wanted {
    out: String,
    column: String,
    agg: Agg,
}

fn group_by_agg(interp: &mut Interp, t: &Table, args: &[Value], style: &[(String, Value)]) -> R<Table> {
    const F: &str = "group_by_agg";
    let Some(by) = arg_get(args, 1) else {
        return e("group_by_agg(t, \"group\", \"value\", \"mean\") needs the column that names the groups");
    };
    let by = names(F, "the second argument", by)?;
    if by.is_empty() {
        return e("group_by_agg: the list of columns to group by is empty");
    }
    let plain = |column: &str, agg: Agg| Wanted { out: format!("{}_{column}", agg.shown()), column: column.to_string(), agg };
    let mut wanted: Vec<Wanted> = Vec::new();
    let spec = arg_get(args, 2).cloned();
    match spec {
        None => return e("group_by_agg(t, \"group\", \"value\", \"mean\") needs a column with values, or a record: `{v = \"mean\", w = \"max\"}`"),
        // `{v = "mean"}`, `{v = ("mean", "max")}`, `{top = ("v", "max")}`
        Some(ref v) if pairs_of(v).is_some() => {
            for (key, how) in pairs_of(v).unwrap_or_default() {
                let is_agg = |v: &Value| matches!(v, Value::Func(_)) || matches!(v, Value::Str(s) if KNOWN.contains(&s.as_ref()) || interp.has_user_fn(s) || BUILTIN_NAMES.contains(&s.as_ref()));
                let own_name = |l: &[Value]| {
                    let from_column = matches!(&l[0], Value::Str(s) if t.col(s).is_some());
                    match (t.col(&key).is_some(), from_column, is_agg(&l[0])) {
                        (true, true, true) => e(format!(
                            "group_by_agg: `{key} = ({}, {})` can mean two things, because `{key}` and {} are both columns -- for a column under a new name, take a name the table does not have; for two values of `{key}`, write `group_by_agg(t, ..., \"{key}\", ({}, {}))`",
                            quoted(&l[0]), quoted(&l[1]), quoted(&l[0]), quoted(&l[0]), quoted(&l[1])
                        )),
                        (is_column, from_column, _) => Ok(!is_column || from_column),
                    }
                };
                match &how {
                    Value::List(l) if l.len() == 2 && own_name(l)? => {
                        let agg = agg_of(interp, F, &l[1])?;
                        let Value::Str(from) = &l[0] else {
                            return e(format!("group_by_agg: `{key}` takes a column and a way to put it together: `{key} = (\"v\", \"max\")`"));
                        };
                        wanted.push(Wanted { out: key, column: from.to_string(), agg });
                    }
                    Value::List(l) => {
                        for how in l.iter() {
                            wanted.push(plain(&key, agg_of(interp, F, how)?));
                        }
                    }
                    how => wanted.push(plain(&key, agg_of(interp, F, how)?)),
                }
            }
        }
        // `(("v", "mean"), ("w", "max"))`
        Some(Value::List(ref l)) if l.iter().any(|v| matches!(v, Value::List(_))) => {
            for pair in l.iter() {
                match pair {
                    Value::List(p) if p.len() == 2 && matches!(p[0], Value::Str(_)) => wanted.push(plain(&display_value(&p[0]), agg_of(interp, F, &p[1])?)),
                    other => return e(format!("group_by_agg: each entry is a pair of a column and a way to put it together, `(\"v\", \"mean\")`, found {}", other.type_name())),
                }
            }
        }
        Some(ref v) => {
            let columns = names(F, "the third argument", v)?;
            let aggs: Vec<Agg> = match arg_get(args, 3).or_else(|| style_entry(style, "agg").map(|(_, v)| v)).cloned() {
                None => vec![Agg::Known("mean")],
                Some(Value::List(l)) => l.iter().map(|v| agg_of(interp, F, v)).collect::<R<_>>()?,
                Some(v) => vec![agg_of(interp, F, &v)?],
            };
            for c in &columns {
                wanted.extend(aggs.iter().map(|a| plain(c, a.clone())));
            }
        }
    }
    if wanted.is_empty() {
        return e("group_by_agg: no column with values is named");
    }
    // Also for a table without rows.
    parse_on_invalid(F, style)?;
    let keys = columns_named(F, t, &by)?;
    let kinds = agreeing(&keys.iter().map(|c| vec![*c]).collect::<Vec<_>>(), t.nrows());
    let mut rows: Vec<Vec<usize>> = vec![Vec::new(); kinds.first.len()];
    kinds.of_row.iter().enumerate().for_each(|(r, k)| rows[*k].push(r));
    let mut columns: Vec<(String, Column)> = by.iter().zip(&keys).map(|(n, c)| (n.clone(), take(c, &some(&kinds.first)))).collect();
    for w in &wanted {
        let c = column(F, t, &w.column)?;
        let cells = rows.iter().map(|rows| w.agg.of(interp, F, &w.column, c, rows, style)).collect::<R<Vec<_>>>()?;
        columns.push((w.out.clone(), cells_to_column(F, &w.out, cells)?));
    }
    let mut seen = HashSet::new();
    if let Some((n, _)) = columns.iter().find(|(n, _)| !seen.insert(n.as_str())) {
        return e(format!("group_by_agg: there would be two columns `{n}` -- name them: `{{low = (\"v\", \"min\"), high = (\"v\", \"max\")}}`"));
    }
    made(F, columns)
}

/// The groups of `by` and one number for each, for a picture.
pub(crate) fn grouped(interp: &mut Interp, f: &str, t: &Table, by: &str, value: &str, how: &str) -> R<Vec<f64>> {
    let agg = agg_of(interp, f, &Value::Str(how.into()))?;
    let (key, c) = (column(f, t, by)?, column(f, t, value)?);
    let kinds = agreeing(&[vec![key]], t.nrows());
    let mut rows: Vec<Vec<usize>> = vec![Vec::new(); kinds.first.len()];
    kinds.of_row.iter().enumerate().for_each(|(r, k)| rows[*k].push(r));
    rows.iter().map(|rows| agg.of(interp, f, value, c, rows, &[])?.as_num().map_err(wrong)).collect()
}

// ---- wide and long ----

/// `pivot(t, "day", "sensor", "temp")`: a row for each day, a column for each
/// sensor.
fn pivot(interp: &mut Interp, t: &Table, args: &[Value], style: &[(String, Value)]) -> R<Table> {
    const F: &str = "pivot";
    let (Some(rows), Some(across), Some(values)) = (arg_get(args, 1), arg_get(args, 2), arg_get(args, 3)) else {
        return e("pivot(t, \"rows\", \"columns\", \"values\", [agg]) needs the columns that become the rows, the columns and the cells");
    };
    let by = names(F, "what becomes the rows", rows)?;
    let one = |what: &str, v: &Value| match v {
        Value::Str(s) => Ok(s.to_string()),
        other => e(format!("pivot: {what} is the name of one column, found {}", other.type_name())),
    };
    let (across, values) = (one("what becomes the columns", across)?, one("what fills the cells", values)?);
    if by.is_empty() || by.contains(&across) {
        return e("pivot: the rows and the columns come from different columns of the table");
    }
    let agg = match arg_get(args, 4).or_else(|| style_entry(style, "agg").map(|(_, v)| v)).cloned() {
        Some(v) => Some(agg_of(interp, F, &v)?),
        None => None,
    };
    let (keys, heads, cells) = (columns_named(F, t, &by)?, column(F, t, &across)?, column(F, t, &values)?);
    if let Some(r) = (0..t.nrows()).find(|r| is_missing(heads, *r)) {
        return e(format!("pivot: `{across}` is missing in row {r}, so its value has no column -- `dropna(t, \"{across}\")` leaves such rows out"));
    }
    // Rows and columns in rising order.
    let sorted = |columns: &[&Column]| {
        let kinds = agreeing(&columns.iter().map(|c| vec![*c]).collect::<Vec<_>>(), t.nrows());
        let mut order: Vec<usize> = (0..kinds.first.len()).collect();
        order.sort_by(|a, b| {
            columns.iter().map(|c| compare(c, kinds.first[*a], kinds.first[*b], false)).find(|o| *o != Ordering::Equal).unwrap_or(Ordering::Equal)
        });
        let mut place = vec![0; order.len()];
        order.iter().enumerate().for_each(|(i, k)| place[*k] = i);
        let first: Vec<usize> = order.iter().map(|k| kinds.first[*k]).collect();
        (kinds.of_row.iter().map(|k| place[*k]).collect::<Vec<_>>(), first)
    };
    let ((row, first), (col, head)) = (sorted(&keys), sorted(&[heads]));
    let (height, width) = (first.len(), head.len());
    if width > 10_000 {
        return e(format!("pivot: `{across}` has {width} different values, and each would be a column"));
    }
    room_for(F, height, width)?;
    let mut parts: Vec<Vec<usize>> = vec![Vec::new(); height * width];
    (0..t.nrows()).for_each(|r| parts[col[r] * height + row[r]].push(r));
    if let Some(part) = parts.iter().find(|p| p.len() > 1).filter(|_| agg.is_none()) {
        let at: Vec<String> = by.iter().zip(&keys).map(|(n, c)| format!("{n} = {}", display_value(&cell_of(c, part[0])))).collect();
        return e(format!(
            "pivot: {} values for {}, {across} = {} -- say what to do with them: agg=\"mean\", \"sum\", \"first\" or a function",
            part.len(),
            at.join(", "),
            display_value(&cell_of(heads, part[0]))
        ));
    }
    parse_on_invalid(F, style)?;
    let fill = style_entry(style, "fill").map(|(_, v)| v.clone());
    let mut columns: Vec<(String, Column)> = by.iter().zip(&keys).map(|(n, c)| (n.clone(), take(c, &some(&first)))).collect();
    let agg = agg.unwrap_or(Agg::Known("first"));
    for (c, at) in head.iter().enumerate() {
        let name = match heads {
            Column::Num(v) if v.is_logical() => (v[*at] != 0.0).to_string(),
            Column::Num(v) => fmt_num(v[*at]),
            Column::Str(v) => v[*at].clone(),
        };
        let mut got: Vec<Option<Value>> = Vec::with_capacity(height);
        for part in &parts[c * height..(c + 1) * height] {
            got.push(if part.is_empty() { None } else { Some(agg.of(interp, F, &values, cells, part, style)?) });
        }
        let text = got.iter().flatten().any(|v| matches!(v, Value::Str(_)));
        let empty = match (&fill, text) {
            (Some(v), _) => v.clone(),
            (None, true) => Value::Str("".into()),
            (None, false) => Value::Num(f64::NAN),
        };
        columns.push((name.clone(), cells_to_column(F, &name, got.into_iter().map(|v| v.unwrap_or_else(|| empty.clone())).collect())?));
    }
    let mut seen = HashSet::new();
    if let Some((n, _)) = columns.iter().find(|(n, _)| !seen.insert(n.as_str())) {
        return e(format!("pivot: there would be two columns `{n}` -- a value of `{across}` has the name of another column, or two numbers are shown alike"));
    }
    made(F, columns)
}

/// `melt(t, "day")`: a row for each cell, the other way round.
fn melt(t: &Table, args: &[Value], style: &[(String, Value)]) -> R<Table> {
    const F: &str = "melt";
    let keep = match arg_get(args, 1).or_else(|| style_entry(style, "keep").map(|(_, v)| v)) {
        Some(v) => names(F, "what stays", v)?,
        None => Vec::new(),
    };
    let kept = columns_named(F, t, &keep)?;
    let wide = match arg_get(args, 2).or_else(|| style_entry(style, "columns").map(|(_, v)| v)) {
        Some(v) => names(F, "columns=", v)?,
        None => t.column_names().into_iter().filter(|n| !keep.iter().any(|k| k == n)).map(String::from).collect(),
    };
    let cells = columns_named(F, t, &wide)?;
    if cells.is_empty() {
        return e("melt: every column stays, so there is none to turn into rows");
    }
    if let (Some(a), Some(b)) = (cells.iter().position(|c| matches!(c, Column::Num(_))), cells.iter().position(|c| matches!(c, Column::Str(_)))) {
        return e(format!("melt: `{}` holds numbers and `{}` text, which cannot be one column -- keep one of them (`melt(t, (\"id\", \"{}\"))`), or choose with columns=", wide[a], wide[b], wide[b]));
    }
    let name = style_str(style, "name").unwrap_or_else(|| "variable".to_string());
    let value = style_str(style, "value").unwrap_or_else(|| "value".to_string());
    let (n, k) = (t.nrows(), cells.len());
    room_for(F, n * k, keep.len() + 2)?;
    let again: Vec<Option<usize>> = (0..n * k).map(|i| Some(i % n)).collect();
    let mut columns: Vec<(String, Column)> = keep.iter().zip(&kept).map(|(name, c)| (name.clone(), take(c, &again))).collect();
    columns.push((name.clone(), Column::Str(wide.iter().flat_map(|w| std::iter::repeat_n(w.clone(), n)).collect())));
    columns.push((
        value.clone(),
        if matches!(cells[0], Column::Num(_)) {
            let logical = cells.iter().all(|c| matches!(c, Column::Num(v) if v.is_logical()));
            Column::Num(cells.iter().flat_map(|c| if let Column::Num(v) = c { v.to_vec() } else { Vec::new() }).collect::<Nums>().as_logical(logical))
        } else {
            Column::Str(cells.iter().flat_map(|c| if let Column::Str(v) = c { v.clone() } else { Vec::new() }).collect())
        },
    ));
    let mut seen = HashSet::new();
    if let Some((n, _)) = columns.iter().find(|(n, _)| !seen.insert(n.as_str())) {
        return e(format!("melt: there is a column `{n}` already -- choose other names: name=\"quantity\", value=\"reading\""));
    }
    made(F, columns)
}

// ---- t[...] ----

pub(crate) enum Rows {
    One(usize),
    Many(Vec<usize>),
}

fn is_text_list(v: &Value) -> bool {
    matches!(v, Value::List(l) if !l.is_empty() && l.iter().all(|v| matches!(v, Value::Str(_))))
}

const NO_CONDITION: &str = "this index is 0 or 1 for each row of the table, which would pick rows 0 and 1 again and again -- as a condition, write `t[x == 1]`";

impl Interp {
    /// `t[2]`, `t[t.v > 1]`, `t[0:9]`, `t["v"]`, `t[("a", "b")]`, `t[t.v > 1, "a"]`.
    pub(crate) fn index_table(&mut self, t: &Table, indices: &[Idx]) -> R<Value> {
        match indices {
            [rows] => {
                let at = self.eval_idx(rows, t.nrows())?;
                match &at {
                    EvaluatedIdx::Expr(v) if is_text_list(v) => {
                        let wanted = names("t[...]", "a column", v)?;
                        columns_named("t[...]", t, &wanted)?;
                        return Ok(Value::Table(Arc::new(t.select(&wanted).map(|out| match t.index_col_name() {
                            Some(n) if out.col(n).is_none() => out.reset_index(),
                            _ => out,
                        }).map_err(wrong)?)));
                    }
                    EvaluatedIdx::Expr(Value::Str(name)) if t.index_col_name().is_none() => return Ok(column_value(column("t[...]", t, name)?)),
                    // A label may name several rows.
                    EvaluatedIdx::Expr(key @ (Value::Num(_) | Value::Str(_))) if t.index_col_name().is_some() && !matches!(rows, Idx::Expr(ex) if self.counts_from_the_end(ex)) => {
                        return Ok(table_rows_value(t, &labelled(t, key)?));
                    }
                    _ => {}
                }
                Ok(match self.table_rows_at(t, rows, at)? {
                    Rows::One(r) => table_row_record(t.row_values(r)),
                    Rows::Many(rows) => Value::Table(Arc::new(take_rows(t, &rows))),
                })
            }
            [rows, columns] => {
                let rows = self.table_rows(t, rows)?;
                let all = t.column_names();
                let wanted: Vec<String> = match self.eval_idx(columns, t.ncols())? {
                    EvaluatedIdx::Expr(Value::Str(name)) => {
                        let c = column("t[...]", t, &name)?;
                        return Ok(match rows {
                            Rows::One(r) => cell_of(c, r),
                            Rows::Many(rows) => column_value(&take(c, &some(&rows))),
                        });
                    }
                    EvaluatedIdx::Expr(v) if is_text_list(&v) => names("t[...]", "a column", &v)?,
                    at => match self.sel_checked(at, t.ncols())? {
                        Sel::Scalar(c) => {
                            let name = all.get(c).ok_or_else(|| wrong(format!("t[...]: column {c}, but the table has {}", t.ncols())))?;
                            let c = t.col(name).expect("its own name");
                            return Ok(match rows {
                                Rows::One(r) => cell_of(c, r),
                                Rows::Many(rows) => column_value(&take(c, &some(&rows))),
                            });
                        }
                        Sel::Many(cs) => cs
                            .into_iter()
                            .map(|c| all.get(c).map(|n| n.to_string()).ok_or_else(|| wrong(format!("t[...]: column {c}, but the table has {}", t.ncols()))))
                            .collect::<R<_>>()?,
                    },
                };
                let columns = columns_named("t[...]", t, &wanted)?;
                Ok(match rows {
                    Rows::One(r) => table_row_record(
                        wanted.iter().zip(columns).map(|(n, c)| (n.clone(), match c {
                            Column::Num(v) if v.is_logical() => Cell::Bool(v[r] != 0.0),
                            Column::Num(v) => Cell::Num(v[r]),
                            Column::Str(v) => Cell::Str(v[r].clone()),
                        })).collect(),
                    ),
                    Rows::Many(rows) => {
                        let rows = some(&rows);
                        let columns: Vec<_> = wanted.iter().cloned().zip(columns.into_iter().map(|c| take(c, &rows))).collect();
                        no_twins("t[...]", &columns)?;
                        Value::Table(Arc::new(with_index_of(made("t[...]", columns)?, t)))
                    }
                })
            }
            _ => e("a table takes one index for the rows, or two for rows and columns: `t[t.v > 1]`, `t[0:9, \"v\"]`"),
        }
    }

    /// `t["v"] = values`, `t[t.v < 0, "v"] = 0`, `t[3, "name"] = "x"`.
    pub(crate) fn assign_table_cells(&mut self, name: &str, indices: &[Idx], op: &str, rhs: &Expr) -> R<()> {
        let table = |me: &Self| match me.var_get(name) {
            Some(Value::Table(t)) => Ok(Arc::clone(t)),
            _ => e(format!("`{name}` changed type during assignment")),
        };
        let t = table(self)?;
        let (rows, columns) = match indices {
            [Idx::Expr(at)] => match self.eval(at)? {
                Value::Str(field) if t.index_col_name().is_none() => {
                    drop(t);
                    return self.assign_table_column(name, &field, op, rhs);
                }
                Value::Str(field) => {
                    let by = t.index_col_name().unwrap_or_default();
                    let dot = if t.col(&field).is_some() { format!("`{name}.{field} = ...`") } else { format!("`{name}.column = ...`") };
                    return e(format!("{name}[\"{field}\"] = ...: the rows of this table are looked up by `{by}`, so one text in brackets is a row -- a column is written as {dot}, one cell as `{name}[row, \"column\"] = ...`"));
                }
                _ => return e(format!("{name}[...] = ... writes a column by its name, or cells with rows and a column: `{name}[{name}.v < 0, \"v\"] = 0`")),
            },
            [rows, columns] => (rows, columns),
            _ => return e(format!("{name}[...] = ... writes a column by its name, or cells with rows and a column: `{name}[{name}.v < 0, \"v\"] = 0`")),
        };
        let (rows, wanted) = self.table_cells(name, &t, rows, columns)?;
        drop(t);
        self.write_cells(name, &rows, &wanted, op, rhs)
    }

    /// The rows and the columns that `t[rows, columns]` names.
    pub(crate) fn table_cells(&mut self, name: &str, t: &Table, rows: &Idx, columns: &Idx) -> R<(Vec<usize>, Vec<String>)> {
        let rows = match self.table_rows(t, rows)? {
            Rows::One(r) => vec![r],
            Rows::Many(rows) => rows,
        };
        let wanted = match self.eval_idx(columns, t.ncols())? {
            EvaluatedIdx::Expr(Value::Str(c)) => vec![c.to_string()],
            EvaluatedIdx::Expr(v) if is_text_list(&v) => names(name, "a column", &v)?,
            at => match self.sel_checked(at, t.ncols())? {
                Sel::Scalar(c) => vec![c],
                Sel::Many(cs) => cs,
            }
            .into_iter()
            .map(|c| t.column_names().get(c).map(|n| n.to_string()).ok_or_else(|| wrong(format!("{name}[...]: column {c}, but the table has {}", t.ncols()))))
            .collect::<R<_>>()?,
        };
        Ok((rows, wanted))
    }

    /// Cells of the table in `name`, the rows counted from 0.
    pub(crate) fn write_cells(&mut self, name: &str, rows: &[usize], wanted: &[String], op: &str, rhs: &Expr) -> R<()> {
        let v = self.eval(rhs)?;
        // Read after `rhs`, which may itself have written to `name`.
        let t = match self.var_get(name) {
            Some(Value::Table(t)) => Arc::clone(t),
            _ => return e(format!("`{name}` changed type during assignment")),
        };
        if let Some(r) = rows.iter().find(|r| **r >= t.nrows()) {
            return e(format!("{name}: there is no row {r}, the table has {} rows", t.nrows()));
        }
        let each = across(name, v, rows.len(), wanted)?;
        let mut new = Vec::with_capacity(wanted.len());
        for (w, v) in wanted.iter().zip(each) {
            let who = format!("{name}[..., \"{w}\"]");
            let old = column(name, &t, w)?;
            let v = if op.is_empty() {
                v
            } else {
                if matches!(old, Column::Str(_)) {
                    return e(format!("{who} {op}= ...: `{w}` is a column of text"));
                }
                self.binop(op, column_value(&take(old, &some(rows))), v)?
            };
            let cells = value_to_column(&who, &v, Some(rows.len()))?;
            match (old, &cells) {
                (Column::Num(_), Column::Str(_)) => return e(format!("{who} = ...: `{w}` is a column of numbers, the value is text")),
                (Column::Str(_), Column::Num(_)) => return e(format!("{who} = ...: `{w}` is a column of text, the value is a number")),
                _ if cells.len() != rows.len() => return e(format!("{who} = ...: {} values for {} rows", cells.len(), rows.len())),
                _ => new.push(cells),
            }
        }
        // Drop this second reference so the write below copies no column.
        drop(t);
        let mut t = match self.var_take(name) {
            Some(Value::Table(t)) => t,
            Some(other) => {
                self.var_put(name, other);
                return e(format!("`{name}` changed type during assignment"));
            }
            None => return e(format!("`{name}` is not defined")),
        };
        let own = Arc::make_mut(&mut t);
        for (w, cells) in wanted.iter().zip(new) {
            match (own.col_mut(w), cells) {
                (Some(Column::Num(old)), Column::Num(cells)) => {
                    // In a true/false column 1 is true and 0 is false.
                    let logical = old.is_logical() && (cells.is_logical() || op.is_empty() && cells.iter().all(|x| *x == 0.0 || *x == 1.0));
                    rows.iter().zip(cells).for_each(|(r, x)| old[*r] = x);
                    old.mark_logical(logical);
                }
                (Some(Column::Str(old)), Column::Str(cells)) => rows.iter().zip(cells).for_each(|(r, x)| old[*r] = x),
                _ => {}
            }
        }
        self.var_put(name, Value::Table(t));
        Ok(())
    }

    /// The rows that `idx` names in `t[idx]` or `t[idx, "v"]`.
    pub(crate) fn table_rows(&mut self, t: &Table, idx: &Idx) -> R<Rows> {
        let at = self.eval_idx(idx, t.nrows())?;
        self.table_rows_at(t, idx, at)
    }

    pub(crate) fn table_rows_at(&mut self, t: &Table, idx: &Idx, at: EvaluatedIdx) -> R<Rows> {
        // `end` counts rows, also in a table with an index.
        if t.index_col_name().is_some() && matches!(idx, Idx::Expr(ex) if self.counts_from_the_end(ex)) {
            return self.counted_rows(t, at);
        }
        // `t[u.hot]` of a file, where true and false are 1 and 0. Two rows are
        // too few for `counted_rows` to see that the numbers are no places.
        if let (Idx::Expr(ex), EvaluatedIdx::Expr(Value::Vec(x)), None) = (idx, &at, t.index_col_name()) {
            if x.len() == t.nrows() && x.iter().all(|x| *x == 0.0 || *x == 1.0) && self.is_a_column(ex) {
                return e(NO_CONDITION);
            }
        }
        self.rows_meant(t, at)
    }

    /// `u.hot` or `u["hot"]` of a table `u`.
    fn is_a_column(&self, ex: &Expr) -> bool {
        let (value, by_name) = match ex {
            Expr::Field { value, .. } => (value, true),
            Expr::Index { value, indices } => (value, matches!(indices.as_slice(), [Idx::Expr(Expr::Str(_) | Expr::RawStr(_))])),
            _ => return false,
        };
        by_name && matches!(value.as_ref(), Expr::Name(n) if matches!(self.var_get(n), Some(Value::Table(_))))
    }

    fn counts_from_the_end(&self, ex: &Expr) -> bool {
        match ex {
            Expr::Name(n) => matches!(n.as_str(), "end" | "last" | "middle") && !self.var_contains(n),
            // Its own length counts inside another index.
            Expr::Index { value, .. } => self.counts_from_the_end(value),
            ex => {
                let mut found = false;
                crate::check::each_part(ex, &mut |part| found |= self.counts_from_the_end(part));
                found
            }
        }
    }

    fn rows_meant(&mut self, t: &Table, at: EvaluatedIdx) -> R<Rows> {
        let at = match at {
            // What `map` gives, and a condition on text columns.
            EvaluatedIdx::Expr(Value::List(l)) if !l.is_empty() && l.iter().all(|v| matches!(v, Value::Bool(_))) => {
                EvaluatedIdx::Expr(Value::Mask(l.iter().map(|v| matches!(v, Value::Bool(true))).collect()))
            }
            at => at,
        };
        if let Some(by) = t.index_col_name() {
            match &at {
                EvaluatedIdx::Expr(key @ (Value::Num(_) | Value::Str(_) | Value::Bool(_))) => {
                    let rows = labelled(t, key)?;
                    return Ok(if rows.len() == 1 { Rows::One(rows[0]) } else { Rows::Many(rows) });
                }
                EvaluatedIdx::Expr(Value::Vec(labels)) => {
                    let rows = labels.iter().map(|x| labelled(t, &Value::Num(*x))).collect::<R<Vec<_>>>()?;
                    return Ok(Rows::Many(rows.concat()));
                }
                EvaluatedIdx::Expr(Value::List(labels)) if !labels.is_empty() => {
                    let rows = labels.iter().map(|v| labelled(t, v)).collect::<R<Vec<_>>>()?;
                    return Ok(Rows::Many(rows.concat()));
                }
                EvaluatedIdx::Slice { lo: None, hi: None, step: None } | EvaluatedIdx::Expr(_) => {}
                EvaluatedIdx::Slice { .. } => {
                    return e(format!("the rows of this table are looked up by `{by}` -- `t.index()[0:9]` counts them, and so does `t.head(10)`"));
                }
            }
        }
        if let EvaluatedIdx::Expr(v @ Value::Str(_)) = &at {
            return e(format!("the rows of this table are counted from 0, there is none called {} -- a condition finds them: `t[t.name == \"x\", \"v\"]`", display_value(v)));
        }
        self.counted_rows(t, at)
    }

    fn counted_rows(&mut self, t: &Table, at: EvaluatedIdx) -> R<Rows> {
        let n = t.nrows();
        // Numbers that were a condition once: rows 0 and 1 again and again is
        // not what is meant.
        if let EvaluatedIdx::Expr(Value::Vec(x)) = &at {
            if n > 2 && x.len() == n && x.iter().all(|x| *x == 0.0 || *x == 1.0) {
                return e(NO_CONDITION);
            }
        }
        match self.sel_checked(at, n)? {
            Sel::Scalar(r) if r < n => Ok(Rows::One(r)),
            Sel::Scalar(r) => e(format!("row {r}, but the table has {n} rows, the last one is {}", n as f64 - 1.0)),
            Sel::Many(rows) => match rows.iter().find(|r| **r >= n) {
                Some(r) => e(format!("row {r}, but the table has {n} rows")),
                None => Ok(Rows::Many(rows)),
            },
        }
    }
}

/// What each of the columns gets: one value goes to all of them, several are
/// one for each column, a matrix has the cells themselves.
fn across(name: &str, v: Value, rows: usize, wanted: &[String]) -> R<Vec<Value>> {
    let n = wanted.len();
    if n == 1 {
        return Ok(vec![v]);
    }
    let each: Vec<Value> = match &v {
        Value::Vec(x) => x.iter().map(|x| Value::Num(*x)).collect(),
        Value::Mask(x) => x.iter().map(|x| Value::Bool(*x)).collect(),
        Value::List(x) => x.to_vec(),
        Value::Mat(m) if (m.rows(), m.cols()) == (rows, n) => m.as_slice().chunks(rows.max(1)).map(|c| Value::Vec(Arc::new(c.to_vec()))).collect(),
        Value::Mat(m) => return e(format!("{name}[...] = ...: a matrix of {} x {} for {rows} rows and {n} columns", m.rows(), m.cols())),
        _ => return Ok(vec![v; n]),
    };
    if each.len() != n {
        return e(format!("{name}[...] = ...: {} values for {n} columns ({}) -- give one for each column, or a matrix with {rows} rows and {n} columns", each.len(), wanted.join(", ")));
    }
    Ok(each)
}

fn labelled(t: &Table, key: &Value) -> R<Vec<usize>> {
    let by = t.index_col_name().unwrap_or_default().to_string();
    let key = match key {
        Value::Num(n) => Cell::Num(*n),
        Value::Bool(b) => Cell::Bool(*b),
        Value::Str(s) => Cell::Str(s.to_string()),
        other => return e(format!("the rows of this table are looked up by `{by}`, with a number or a text, found {}", other.type_name())),
    };
    t.rows_by_index(&by, &key).map_err(wrong)
}
