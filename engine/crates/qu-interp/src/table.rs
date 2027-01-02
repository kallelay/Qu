//! A columnar data table (`Value::Table`) — Qu's DataFrame primitive.
//!
//! Storage is column-major (`Vec<(String, Column)>`), matching every fast
//! DataFrame implementation's own reasoning: analytical operations (filter,
//! aggregate, select) touch whole columns, so keeping each column's values
//! contiguous is what makes those operations cheap in the first place.
//!
//! This is deliberately an *eager* table, not a lazy query-planned one: every
//! operation runs immediately and returns a new `Table`, the same way the
//! rest of the M2 interpreter works (`:=`'s lazy dataflow fusion is its own
//! later milestone — see the module doc at the top of `lib.rs` — and a query
//! optimizer over table operations would be the same kind of project, not
//! attempted here). What's real: genuinely columnar Rust `Vec` storage and
//! whole-column operations, which is already far more efficient than a
//! row-of-structs representation would be — just without a planner or
//! multi-core execution on top of it.

use std::borrow::Cow;
use std::fmt::Write as _;

/// A cell that records "no value here" in a numeric column.
fn is_gap(field: &str) -> bool {
    matches!(field, "" | "NA" | "N/A" | "#N/A")
}

/// A whole number that is not the same any more once it is a number: `007`, or
/// one with more digits than a number holds.
fn loses_digits(field: &str) -> bool {
    let digits = field.strip_prefix(['-', '+']).unwrap_or(field);
    let b = digits.as_bytes();
    (b.len() > 15 || (b.len() > 1 && b[0] == b'0'))
        && b.iter().all(u8::is_ascii_digit)
        && (b[0] == b'0' || digits.parse::<f64>().is_ok_and(|v| format!("{v:.0}") != digits))
}

/// What a CSV text looks like, and what its columns are to be.
#[derive(Clone, Debug)]
pub struct CsvOptions {
    pub headers: bool,
    pub sep: String,
    pub decimal: String,
    /// Lines that begin with this are left out, unless it is empty.
    pub comment: String,
    /// For every column that `types` does not name.
    pub every: CsvType,
    pub types: Vec<(String, CsvType)>,
}

impl Default for CsvOptions {
    fn default() -> Self {
        CsvOptions { headers: true, sep: ",".into(), decimal: ".".into(), comment: String::new(), every: CsvType::Auto, types: Vec::new() }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CsvType {
    /// Numbers if every cell is one, else text.
    Auto,
    Text,
    Number,
    Bool,
}

impl CsvType {
    pub fn named(name: &str) -> Result<CsvType, String> {
        Ok(match name {
            "auto" => CsvType::Auto,
            "text" | "string" => CsvType::Text,
            "number" => CsvType::Number,
            "bool" => CsvType::Bool,
            _ => return Err(format!("types=: `{name}` is not a type of a column; there are \"text\", \"number\", \"bool\" and \"auto\"")),
        })
    }
}

/// A text as one CSV field: in quotes where a comma, a line break, a quote or
/// a space at an end would be read as something else (RFC 4180).
fn push_csv_text(out: &mut String, s: &str) {
    if s.contains([',', '"', '\n', '\r']) || s.trim() != s {
        out.push('"');
        out.push_str(&s.replace('"', "\"\""));
        out.push('"');
    } else {
        out.push_str(s);
    }
}

/// The rows of a CSV text. A field that begins with `"` goes to the closing
/// one, across separators and line breaks; `""` inside is one quote.
#[derive(Clone)]
struct CsvRows<'a> {
    rest: &'a str,
    sep: &'a str,
    /// Lines that begin with this are left out, unless it is empty.
    comment: &'a str,
    /// There is a `"` somewhere.
    quotes: bool,
    line: usize,
    /// The line in which the last row began.
    began: usize,
}

/// One row: a line without quotes, or its fields.
enum CsvRow<'a> {
    Plain(&'a str),
    Fields(Vec<Cow<'a, str>>),
}

impl<'a> CsvRow<'a> {
    /// Hands each field on with its place, and counts them.
    fn each(&mut self, sep: &str, mut f: impl FnMut(usize, Cow<'a, str>) -> Result<(), String>) -> Result<usize, String> {
        let mut n = 0;
        match self {
            CsvRow::Plain(line) => {
                for field in line.split(sep) {
                    f(n, Cow::Borrowed(field.trim()))?;
                    n += 1;
                }
            }
            CsvRow::Fields(fields) => {
                for field in fields.iter() {
                    f(n, field.clone())?;
                    n += 1;
                }
            }
        }
        Ok(n)
    }
}

impl<'a> CsvRows<'a> {
    /// The next row that is not empty.
    fn next(&mut self) -> Result<Option<CsvRow<'a>>, String> {
        // A tab that separates is no blank: two of them are three empty cells.
        let blank = |c: char| c.is_whitespace() && !(c == '\t' && self.sep.starts_with(c));
        while !self.rest.is_empty() {
            let end = self.rest.find('\n').unwrap_or(self.rest.len());
            let line = &self.rest[..end];
            self.began = self.line;
            if !self.comment.is_empty() && line.trim_start_matches(blank).starts_with(self.comment) {
                self.rest = self.rest.get(end + 1..).unwrap_or("");
                self.line += 1;
                continue;
            }
            if self.quotes && line.contains('"') {
                return self.quoted().map(|fields| Some(CsvRow::Fields(fields)));
            }
            self.rest = self.rest.get(end + 1..).unwrap_or("");
            self.line += 1;
            if !line.trim_matches(blank).is_empty() {
                return Ok(Some(CsvRow::Plain(line)));
            }
        }
        Ok(None)
    }

    fn quoted(&mut self) -> Result<Vec<Cow<'a, str>>, String> {
        let mut row = Vec::new();
        // Spaces around a field do not count, unless they separate.
        let blank = |c: char| (c == ' ' || c == '\t' || c == '\r') && !self.sep.starts_with(c);
        loop {
            let start = self.rest.trim_start_matches(blank);
            let mut text = Cow::Borrowed("");
            let mut after = start;
            if let Some(inside) = start.strip_prefix('"') {
                let mut from = inside;
                loop {
                    let Some(q) = from.find('"') else {
                        return Err(format!("read_csv: the text that begins with a quote in line {} has no closing one", self.line));
                    };
                    let doubled = from[q + 1..].starts_with('"');
                    let part = &from[..q + usize::from(doubled)];
                    if text.is_empty() {
                        text = Cow::Borrowed(part);
                    } else {
                        text.to_mut().push_str(part);
                    }
                    from = &from[q + 1 + usize::from(doubled)..];
                    if !doubled {
                        break;
                    }
                }
                self.line += text.matches('\n').count();
                after = from;
            }
            // The rest of the field, all of it where there is no quote.
            let line = after.find('\n').unwrap_or(after.len());
            let stop = after[..line].find(self.sep).unwrap_or(line);
            let tail = after[..stop].trim_end();
            if !start.starts_with('"') {
                text = Cow::Borrowed(tail);
            } else if !tail.is_empty() {
                text.to_mut().push_str(tail);
            }
            row.push(text);
            if stop < line {
                self.rest = &after[stop + self.sep.len()..];
                if self.rest.is_empty() {
                    row.push(Cow::Borrowed(""));
                    self.line += 1;
                    return Ok(row);
                }
                continue;
            }
            self.rest = after.get(line + 1..).unwrap_or("");
            self.line += 1;
            return Ok(row);
        }
    }
}

/// Swaps the chosen decimal marker to `.` before `str::parse::<f64>`, the
/// simplest correct approach (no hand-rolled float parsing). A no-op,
/// allocation-free path when `decimal == "."` (the default).
fn normalize_decimal<'a>(field: &'a str, decimal: &str) -> Cow<'a, str> {
    if decimal == "." {
        Cow::Borrowed(field)
    } else {
        Cow::Owned(field.replace(decimal, "."))
    }
}

// `PartialEq` so a `Table` can be compared by CONTENT rather than by
// identity -- see `values_equal`, where a table is a value-like kind and a
// user expects `contains(tables, t)` to find an equal one.
#[derive(Clone, Debug, PartialEq)]
pub enum Column {
    Num(Nums),
    Str(Vec<String>),
}

/// The numbers of a column, and whether they came from true/false values:
/// `t.hot` is then a condition again, so `t[t.hot]` picks the hot rows and
/// not rows 0 and 1. Reads like the vector it holds; a change through
/// `DerefMut` makes it plain numbers.
#[derive(Clone, Debug, Default)]
pub struct Nums {
    v: Vec<f64>,
    logical: bool,
}

impl Nums {
    pub fn is_logical(&self) -> bool {
        self.logical
    }
    /// Marks the values as true/false, if they are all 1 or 0.
    pub fn as_logical(mut self, yes: bool) -> Nums {
        self.logical = yes && self.v.iter().all(|x| *x == 0.0 || *x == 1.0);
        self
    }
    /// As `as_logical`, where the caller knows that all are 1 or 0.
    pub fn mark_logical(&mut self, yes: bool) {
        self.logical = yes;
    }
    pub fn into_vec(self) -> Vec<f64> {
        self.v
    }
    fn shown(&self, row: usize) -> String {
        match (self.logical, self.v[row] != 0.0) {
            (true, true) => "true".to_string(),
            (true, false) => "false".to_string(),
            _ => crate::fmt_num(self.v[row]),
        }
    }
}

impl std::ops::Deref for Nums {
    type Target = Vec<f64>;
    fn deref(&self) -> &Vec<f64> {
        &self.v
    }
}
impl std::ops::DerefMut for Nums {
    fn deref_mut(&mut self) -> &mut Vec<f64> {
        self.logical = false;
        &mut self.v
    }
}
impl From<Vec<f64>> for Nums {
    fn from(v: Vec<f64>) -> Nums {
        Nums { v, logical: false }
    }
}
impl From<&[bool]> for Nums {
    fn from(v: &[bool]) -> Nums {
        Nums { v: v.iter().map(|b| *b as u8 as f64).collect(), logical: true }
    }
}
impl FromIterator<f64> for Nums {
    fn from_iter<I: IntoIterator<Item = f64>>(values: I) -> Nums {
        Vec::from_iter(values).into()
    }
}
impl<'a> IntoIterator for &'a Nums {
    type Item = &'a f64;
    type IntoIter = std::slice::Iter<'a, f64>;
    fn into_iter(self) -> Self::IntoIter {
        self.v.iter()
    }
}
impl IntoIterator for Nums {
    type Item = f64;
    type IntoIter = std::vec::IntoIter<f64>;
    fn into_iter(self) -> Self::IntoIter {
        self.v.into_iter()
    }
}
/// By their numbers: true is 1.
impl PartialEq for Nums {
    fn eq(&self, other: &Nums) -> bool {
        self.v == other.v
    }
}
impl PartialEq<Vec<f64>> for Nums {
    fn eq(&self, other: &Vec<f64>) -> bool {
        self.v == *other
    }
}

/// A single cell value read out of (or written into) a row — the
/// column-type-agnostic currency `row_values`/`rows_by_index`/`insert_row`
/// trade in, so this module never has to depend on `qu-interp`'s `Value`
/// (which itself depends on `Table`). One-to-one with `Column`'s two
/// variants; the interpreter side converts to/from `Value::Num`/`Value::Str`
/// at the boundary (see `lib.rs`'s `eval_index`/the `"at"`/`"insert_row"`
/// builtins).
#[derive(Clone, Debug, PartialEq)]
pub enum Cell {
    Num(f64),
    /// One value of a true/false column.
    Bool(bool),
    Str(String),
}

impl Column {
    pub fn len(&self) -> usize {
        match self {
            Column::Num(v) => v.len(),
            Column::Str(v) => v.len(),
        }
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    fn take(&self, indices: &[usize]) -> Column {
        match self {
            Column::Num(v) => Column::Num(indices.iter().map(|&i| v[i]).collect::<Nums>().as_logical(v.logical)),
            Column::Str(v) => Column::Str(indices.iter().map(|&i| v[i].clone()).collect()),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Table {
    columns: Vec<(String, Column)>,
    /// `index by`/`.index("col")`'s designated lookup-key column (§ row
    /// index, 2026-08-26). `None` is the default auto index (row position
    /// `0, 1, 2, ...`, matching "index is made automatic when none is
    /// specified"); `Some(name)` means row lookups (`table[key]`, but NOT
    /// `.at(i)` — see its own doc comment) use that column's values instead.
    /// Carried through every row/column-preserving transform below (a
    /// `select`/`drop` that still has the index column keeps using it), but
    /// NOT validated eagerly if a transform happens to drop the index
    /// column itself — a stale `index_col` naming a since-removed column is
    /// caught lazily, with a clear error, the next time it's actually used
    /// for a lookup (`rows_by_index`), not proactively on every transform.
    index_col: Option<String>,
}

impl Table {
    pub fn from_columns(columns: Vec<(String, Column)>) -> Result<Table, String> {
        let n = columns.first().map(|(_, c)| c.len());
        if let Some(n) = n {
            for (name, col) in &columns {
                if col.len() != n {
                    return Err(format!(
                        "table: column `{name}` has {} rows, expected {n} (every column must be the same length)",
                        col.len()
                    ));
                }
            }
        }
        Ok(Table { columns, index_col: None })
    }

    pub fn nrows(&self) -> usize {
        self.columns.first().map(|(_, c)| c.len()).unwrap_or(0)
    }
    pub fn ncols(&self) -> usize {
        self.columns.len()
    }
    pub fn column_names(&self) -> Vec<&str> {
        self.columns.iter().map(|(n, _)| n.as_str()).collect()
    }
    pub fn col(&self, name: &str) -> Option<&Column> {
        self.columns.iter().find(|(n, _)| n == name).map(|(_, c)| c)
    }
    pub fn col_mut(&mut self, name: &str) -> Option<&mut Column> {
        self.columns.iter_mut().find(|(n, _)| n == name).map(|(_, c)| c)
    }
    pub fn col_num(&self, name: &str) -> Result<&[f64], String> {
        match self.col(name) {
            Some(Column::Num(v)) => Ok(v),
            Some(Column::Str(_)) => Err(format!("column `{name}` is text, not numeric")),
            None => Err(format!("no column named `{name}` (have: {})", self.column_names().join(", "))),
        }
    }
    /// Any column read as strings — a numeric column is formatted, so string
    /// operations (`group_by`, `filter` equality) work uniformly regardless
    /// of the column's underlying type.
    pub fn col_as_strings(&self, name: &str) -> Result<Vec<String>, String> {
        match self.col(name) {
            Some(Column::Num(v)) => Ok(v.iter().map(|n| crate::fmt_num(*n)).collect()),
            Some(Column::Str(v)) => Ok(v.clone()),
            None => Err(format!("no column named `{name}` (have: {})", self.column_names().join(", "))),
        }
    }

    /// The columns side by side, for a function that needs a matrix. A column
    /// of text has no number to give.
    pub fn to_matrix(&self) -> Result<crate::Matrix, String> {
        let mut data = Vec::with_capacity(self.nrows() * self.ncols());
        let mut cols = 0;
        for (name, col) in &self.columns {
            match col {
                Column::Num(v) => {
                    data.extend_from_slice(v);
                    cols += 1;
                }
                // Names of the rows, as `index` and `crosstab` make them.
                Column::Str(_) if self.index_col_name() == Some(name.as_str()) && self.ncols() > 1 => {}
                Column::Str(_) => {
                    let numbers: Vec<String> = self.columns.iter().filter(|(_, c)| matches!(c, Column::Num(_))).map(|(n, _)| format!("\"{n}\"")).collect();
                    let way = match numbers.len() {
                        0 => String::new(),
                        1..=6 => format!(" -- take the columns with numbers: `t.select({})`", numbers.join(", ")),
                        _ => format!(" -- leave it out: `t.drop(\"{name}\")`"),
                    };
                    return Err(format!("cannot use the table as a matrix: its column `{name}` holds text{way}"));
                }
            }
        }
        Ok(crate::Matrix::from_col_major(self.nrows(), cols, data))
    }

    pub fn select(&self, names: &[String]) -> Result<Table, String> {
        let mut columns = Vec::with_capacity(names.len());
        for name in names {
            let col = self.col(name).ok_or_else(|| {
                format!("no column named `{name}` (have: {})", self.column_names().join(", "))
            })?;
            columns.push((name.clone(), col.clone()));
        }
        Ok(Table { columns, index_col: self.index_col.clone() })
    }

    /// `data.drop(name)` / `data.drop([name1, name2, ...])` — a new `Table`
    /// with the named column(s) removed, every other column untouched and
    /// in its original order. The inverse-ish counterpart to `select`
    /// (which keeps only the named columns); together the pair covers both
    /// "keep these" and "remove these" without forcing a caller to spell
    /// out every OTHER column name just to drop one (the common
    /// `data.drop("target").corrmat()` shape — dropping the label column
    /// before an all-numeric-columns computation).
    ///
    /// Errors the same way `select`/`col` already do (unknown column name,
    /// full column list in the message) rather than silently ignoring a
    /// typo'd name — a silently-kept "target" column would otherwise
    /// corrupt a downstream `corrmat()`/`describe()` with no visible sign
    /// anything went wrong.
    pub fn drop(&self, names: &[String]) -> Result<Table, String> {
        for name in names {
            if self.col(name).is_none() {
                return Err(format!(
                    "drop: no column named `{name}` (have: {})",
                    self.column_names().join(", ")
                ));
            }
        }
        Ok(Table {
            columns: self
                .columns
                .iter()
                .filter(|(n, _)| !names.iter().any(|d| d == n))
                .cloned()
                .collect(),
            index_col: self.index_col.clone(),
        })
    }

    /// These rows, in this order.
    pub fn rows(&self, at: &[usize]) -> Table {
        Table { columns: self.columns.iter().map(|(n, c)| (n.clone(), c.take(at))).collect(), index_col: self.index_col.clone() }
    }

    /// Whether a column holds text, other than the names of the rows.
    pub fn has_text(&self) -> bool {
        self.columns.iter().any(|(n, c)| matches!(c, Column::Str(_)) && self.index_col_name() != Some(n.as_str()))
    }

    pub fn filter_mask(&self, mask: &[bool]) -> Result<Table, String> {
        if mask.len() != self.nrows() {
            return Err(format!(
                "filter: mask has {} entries, table has {} rows",
                mask.len(),
                self.nrows()
            ));
        }
        let indices: Vec<usize> = mask.iter().enumerate().filter(|(_, &m)| m).map(|(i, _)| i).collect();
        Ok(Table {
            columns: self.columns.iter().map(|(n, c)| (n.clone(), c.take(&indices))).collect(),
            index_col: self.index_col.clone(),
        })
    }

    pub fn head(&self, n: usize) -> Table {
        let n = n.min(self.nrows());
        let indices: Vec<usize> = (0..n).collect();
        Table {
            columns: self.columns.iter().map(|(name, c)| (name.clone(), c.take(&indices))).collect(),
            index_col: self.index_col.clone(),
        }
    }

    /// The LAST `n` rows, `head`'s counterpart. Asking to see the end of a
    /// table is as ordinary as asking to see the start, and only one of the
    /// two existed.
    pub fn tail(&self, n: usize) -> Table {
        let n = n.min(self.nrows());
        let indices: Vec<usize> = (self.nrows() - n..self.nrows()).collect();
        Table {
            columns: self.columns.iter().map(|(name, c)| (name.clone(), c.take(&indices))).collect(),
            index_col: self.index_col.clone(),
        }
    }

    /// `index by "col"` / `.index("col")` — designates `col` as the row
    /// lookup key for `table[key]` from now on (numeric or string, whatever
    /// the column holds). Returns a NEW table, matching every other
    /// Qu compound-value operation's immutable/functional convention.
    pub fn index_by(&self, name: &str) -> Result<Table, String> {
        if self.col(name).is_none() {
            return Err(format!(
                "index: no column named `{name}` (have: {})",
                self.column_names().join(", ")
            ));
        }
        Ok(Table {
            columns: self.columns.clone(),
            index_col: Some(name.to_string()),
        })
    }

    /// `.index()` with zero arguments — resets back to the default auto
    /// index (row position `0, 1, 2, ...`). Qu has no null/`nothing`
    /// literal to spell `.index(null)` with, so the agreed workaround is
    /// the zero-arg call (see the interpreter-side `"index"` builtin).
    pub fn reset_index(&self) -> Table {
        Table {
            columns: self.columns.clone(),
            index_col: None,
        }
    }

    pub fn index_col_name(&self) -> Option<&str> {
        self.index_col.as_deref()
    }

    /// One row's values, `(column name, cell)` in column order — the shared
    /// building block `.at(i)` and every `table[key]` lookup hit use to
    /// materialize a `Value::Record` on the `qu-interp` side (kept as
    /// `Cell`, not `Value`, so this module doesn't need to depend on
    /// `Value` — see `Cell`'s own doc comment).
    pub fn row_values(&self, row: usize) -> Vec<(String, Cell)> {
        self.columns
            .iter()
            .map(|(name, col)| {
                let cell = match col {
                    Column::Num(v) if v.logical => Cell::Bool(v[row] != 0.0),
                    Column::Num(v) => Cell::Num(v[row]),
                    Column::Str(v) => Cell::Str(v[row].clone()),
                };
                (name.clone(), cell)
            })
            .collect()
    }

    /// `t.at(i)` — ALWAYS positional row access (pandas' `.iloc`), regardless
    /// of whatever `index by`/`.index()` custom index is currently set. This
    /// is the one way to resolve the ambiguity between "index value" and
    /// "row position" once a custom index exists — `table[key]` reads
    /// through the custom index when one is set, `.at(i)` never does.
    pub fn row_at(&self, i: usize) -> Result<Vec<(String, Cell)>, String> {
        if i >= self.nrows() {
            return Err(format!("at: row index {i} out of bounds ({} rows)", self.nrows()));
        }
        Ok(self.row_values(i))
    }

    /// `table[key]` under a custom index (`index_col` is `Some`) — every row
    /// position whose index-column value equals `key`. Duplicate index
    /// values are explicitly allowed (confirmed with Ahmed, 2026-08-26, same
    /// as pandas): a lookup on a duplicate label returns every matching row,
    /// not an error and not an arbitrarily-picked single row. The caller
    /// (`eval_index`) turns a single match into a bare `Value::Record` and
    /// more than one into a `Value::List` of them.
    ///
    /// A `key` whose type doesn't match the index column's own type (a
    /// string key against a numeric index column, or vice versa) is a clear
    /// error, not a silent "no rows found" — those are two different
    /// problems for a caller to fix.
    pub fn rows_by_index(&self, name: &str, key: &Cell) -> Result<Vec<usize>, String> {
        let col = self.col(name).ok_or_else(|| {
            format!("index column `{name}` no longer exists on this table (have: {})", self.column_names().join(", "))
        })?;
        let key = &match key {
            Cell::Bool(b) if matches!(col, Column::Num(_)) => Cell::Num(*b as u8 as f64),
            key => key.clone(),
        };
        let rows: Vec<usize> = match (col, key) {
            (Column::Num(v), Cell::Num(k)) => {
                v.iter().enumerate().filter(|(_, x)| *x == k).map(|(i, _)| i).collect()
            }
            (Column::Str(v), Cell::Str(k)) => {
                v.iter().enumerate().filter(|(_, x)| *x == k).map(|(i, _)| i).collect()
            }
            (Column::Num(_), Cell::Str(k)) => {
                return Err(format!("index column `{name}` is numeric; `\"{k}\"` is not a valid lookup key"))
            }
            (Column::Str(_), Cell::Num(k)) => {
                return Err(format!("index column `{name}` is text; `{k}` is not a valid lookup key"))
            }
            (_, Cell::Bool(b)) => return Err(format!("index column `{name}` is text; `{b}` is not a valid lookup key")),
        };
        if rows.is_empty() {
            let hint = match key {
                Cell::Str(k) if self.col(k).is_some() => format!(" -- `{k}` is a column: with an index, text in brackets names a row, and `t.{k}` the column"),
                _ => String::new(),
            };
            let key = match key {
                Cell::Num(k) => crate::fmt_num(*k),
                Cell::Bool(b) => b.to_string(),
                Cell::Str(k) => format!("\"{k}\""),
            };
            return Err(format!("no row with index value {key} in column `{name}`{hint}"));
        }
        Ok(rows)
    }

    /// `drop_row(t, i)` / `drop_row(t, [i, j, ...])` — a new `Table` with
    /// row `i` (or every row named in the list) removed, every other row
    /// untouched and in its original order. Distinct from column-`drop`
    /// (which stays a plain `drop(t, "col")`, landed separately for the
    /// `corrmat()` pipeline) rather than an overload of it: `drop(t, 2)`
    /// would be genuinely ambiguous between "drop the column named `2`"
    /// (column names are arbitrary strings, `display_value` would happily
    /// turn `2` into `"2"`) and "drop row 2" — two distinct names sidestep
    /// that ambiguity entirely, matching `insert_row`/`insert_column`'s own
    /// distinct-names split below.
    ///
    /// Takes a slice so both the single-index and multi-index call shapes
    /// (dispatched by `row_indices_arg` on the `qu-interp` side) share one
    /// implementation. Every index is validated up front, before any row is
    /// actually removed, so an out-of-range index anywhere in a multi-row
    /// call drops nothing rather than partially applying; duplicate indices
    /// in `rows` are harmless (deduped via the `HashSet`, not an error and
    /// not double-removed).
    pub fn drop_row(&self, rows: &[usize]) -> Result<Table, String> {
        for &i in rows {
            if i >= self.nrows() {
                return Err(format!("drop_row: row index {i} out of bounds ({} rows)", self.nrows()));
            }
        }
        let drop_set: std::collections::HashSet<usize> = rows.iter().copied().collect();
        let indices: Vec<usize> = (0..self.nrows()).filter(|r| !drop_set.contains(r)).collect();
        Ok(Table {
            columns: self.columns.iter().map(|(n, c)| (n.clone(), c.take(&indices))).collect(),
            index_col: self.index_col.clone(),
        })
    }

    /// `insert_column(t, "name", values, [pos=])` — a new `Table` with a
    /// new column inserted at `pos` (default: appended at the end).
    /// `values` must have exactly as many rows as the table already has
    /// (unless the table is currently empty, i.e. has no rows yet).
    pub fn insert_column(&self, name: &str, values: Column, pos: Option<usize>) -> Result<Table, String> {
        if self.col(name).is_some() {
            return Err(format!("insert_column: column `{name}` already exists"));
        }
        if self.nrows() > 0 && values.len() != self.nrows() {
            return Err(format!(
                "insert_column: `{name}` has {} rows, table has {}",
                values.len(),
                self.nrows()
            ));
        }
        let mut columns = self.columns.clone();
        let pos = pos.unwrap_or(columns.len()).min(columns.len());
        columns.insert(pos, (name.to_string(), values));
        Ok(Table { columns, index_col: self.index_col.clone() })
    }

    /// Write one column: an existing name keeps its place, a new one goes
    /// last. The caller has checked the length.
    pub fn set_column(&mut self, name: &str, values: Column) {
        debug_assert!(self.columns.is_empty() || values.len() == self.nrows());
        match self.columns.iter_mut().find(|(n, _)| n == name) {
            Some(slot) => slot.1 = values,
            None => self.columns.push((name.to_string(), values)),
        }
    }

    /// Move an existing column to position `pos`, or to the end if `pos` is
    /// past it.
    pub fn move_column(&mut self, name: &str, pos: usize) {
        if let Some(i) = self.columns.iter().position(|(n, _)| n == name) {
            let column = self.columns.remove(i);
            self.columns.insert(pos.min(self.columns.len()), column);
        }
    }

    /// `insert_row(t, i, record)` — a new `Table` with a new row inserted at
    /// position `i` (`0..=nrows()`; `i == nrows()` appends). `values` must
    /// supply exactly one cell per existing column (matched by name, order
    /// doesn't matter — a record's field order needn't match the table's
    /// column order) of the matching type (a numeric column needs
    /// `Cell::Num`, a text column needs `Cell::Str`).
    pub fn insert_row(&self, i: usize, values: &[(String, Cell)]) -> Result<Table, String> {
        if i > self.nrows() {
            return Err(format!("insert_row: row index {i} out of bounds (0..={})", self.nrows()));
        }
        for (name, _) in &self.columns {
            if !values.iter().any(|(n, _)| n == name) {
                return Err(format!("insert_row: missing value for column `{name}`"));
            }
        }
        for (name, _) in values {
            if self.col(name).is_none() {
                return Err(format!(
                    "insert_row: no column named `{name}` (have: {})",
                    self.column_names().join(", ")
                ));
            }
        }
        let mut columns = self.columns.clone();
        for (name, col) in columns.iter_mut() {
            let (_, cell) = values.iter().find(|(n, _)| n == name).unwrap();
            match (col, cell) {
                (Column::Num(v), Cell::Num(x)) => v.insert(i, *x),
                (Column::Num(v), Cell::Bool(b)) => {
                    let logical = v.logical;
                    v.insert(i, *b as u8 as f64);
                    v.logical = logical;
                }
                (Column::Str(v), Cell::Str(s)) => v.insert(i, s.clone()),
                (Column::Num(_), Cell::Str(s)) => {
                    return Err(format!("insert_row: column `{name}` is numeric; `\"{s}\"` is not a valid value"))
                }
                (Column::Str(_), Cell::Num(x)) => {
                    return Err(format!("insert_row: column `{name}` is text; `{x}` is not a valid value"))
                }
                (Column::Str(_), Cell::Bool(b)) => {
                    return Err(format!("insert_row: column `{name}` is text; `{b}` is not a valid value"))
                }
            }
        }
        Ok(Table { columns, index_col: self.index_col.clone() })
    }

    /// Minimal RFC-4180-ish CSV parser: no quoted-field escaping — adequate
    /// for numeric/simple-text data exported by common tools, not a full CSV
    /// grammar. A column is numeric if every row in it parses as a float or
    /// is a gap (see `is_gap`; read as NaN) and at least one is a float;
    /// otherwise the whole column is text. Single-pass, low-allocation
    /// CSV parse. The naive approach (buffer every field as an owned `String`
    /// into a `Vec<Vec<String>>`, then parse each column to `f64` in a second
    /// pass) allocates one `String` per cell even for purely numeric columns,
    /// just to immediately parse it and throw it away — for a 500k-row file
    /// that's a million wasted heap allocations. This instead parses each
    /// numeric field straight from its borrowed `&str` slice into a
    /// pre-sized `Vec<f64>`; a `String` is only ever allocated for a column
    /// that turns out to genuinely be text (or the rare row where a numeric
    /// column hits a non-numeric cell, e.g. a trailing blank/`NaN` field —
    /// that column retroactively converts its `f64`s-so-far to strings and
    /// continues as `Str`, so correctness matches the old all-or-nothing-
    /// per-column behavior without paying its cost on the common all-numeric
    /// path).
    ///
    /// `sep` is the field delimiter (default `","`; any string works as a
    /// `str::split` pattern, so a single character like `";"`/`"\t"`/`"|"`
    /// is the common case but a genuinely multi-character delimiter also
    /// works). `decimal` is the decimal-point marker used when parsing a
    /// numeric field: `"."` (default) parses fields as plain Rust floats;
    /// `","` first swaps every `,` in the field to `.` before parsing, the
    /// European convention. The two combine for the standard European CSV
    /// export shape: `sep=";"` + `decimal=","` (comma is already spoken for
    /// as the decimal mark, so semicolon takes over as the field separator).
    ///
    /// Deliberately does **not** attempt to auto-detect the decimal
    /// convention per field (e.g. retrying `"3,14"` as comma-decimal when
    /// `decimal="."` fails to parse it): a lone comma is genuinely ambiguous
    /// between a decimal mark and a thousands separator (`"1,234"` is either
    /// `1.234` or `1234`), and there is no safe, narrow rule that resolves
    /// that ambiguity from a single field in isolation — even a same-column
    /// "established convention" check breaks on the common case where the
    /// very first ambiguous value in a column has nothing to compare against
    /// yet. Silently guessing wrong here would be exactly the class of
    /// silent-wrong-result bug this codebase's bug-hunt passes exist to catch,
    /// not reproduce. The explicit `decimal=` kwarg is the correct, safe way
    /// to handle this; when it's absent, an unparseable field falls back to
    /// making the whole column text, same as always — visible, not silent.
    pub fn from_csv(text: &str) -> Result<Table, String> {
        Table::from_csv_opts(text, true, ",", ".")
    }

    /// Auto-generated column names for headerless data (`headers=false`):
    /// `col1`, `col2`, ... (1-indexed) — Qu has no other established
    /// auto-naming convention for a table's columns to reuse, so this is the
    /// one other `headers=false` call sites should also follow.
    pub fn auto_column_name(i: usize) -> String {
        format!("col{}", i + 1)
    }

    pub fn from_csv_opts(text: &str, headers: bool, sep: &str, decimal: &str) -> Result<Table, String> {
        let options = CsvOptions { headers, sep: sep.into(), decimal: decimal.into(), ..Default::default() };
        Table::from_csv_with(text, &options).map(|(table, _)| table)
    }

    /// The table, and each column of numbers that had a cell which is not the
    /// same as a number (`007`), with that cell.
    pub fn from_csv_with(text: &str, options: &CsvOptions) -> Result<(Table, Vec<(String, String)>), String> {
        let CsvOptions { headers, sep, decimal, comment, every, types } = options;
        let (headers, sep, decimal, comment) = (*headers, sep.as_str(), decimal.as_str(), comment.as_str());
        if sep.is_empty() {
            return Err("read_csv: sep can't be empty".to_string());
        }
        // The mark that some programs put in front of UTF-8.
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        // Old files end their lines with a carriage return alone.
        let text = if text.contains('\r') && !text.contains('\n') { Cow::Owned(text.replace('\r', "\n")) } else { Cow::Borrowed(text) };
        let text = text.as_ref();
        let start = CsvRows { rest: text, sep, comment, quotes: text.contains('"'), line: 1, began: 1 };
        // The first `rows` cells of column `i`, as they are written.
        let written = |i: usize, rows: usize| -> Result<Vec<String>, String> {
            let (mut lines, mut cells) = (start.clone(), Vec::with_capacity(rows + 1));
            if headers {
                lines.next()?;
            }
            while cells.len() < rows {
                let Some(mut row) = lines.next()? else { break };
                row.each(sep, |k, field| {
                    if k == i {
                        cells.push(field.into_owned());
                    }
                    Ok(())
                })?;
            }
            Ok(cells)
        };
        let mut lines = start.clone();
        let mut row = lines.next()?.ok_or("read_csv: empty file")?;
        let names: Vec<String> = if headers {
            let mut names = Vec::new();
            row.each(sep, |_, s| {
                names.push(s.to_string());
                Ok(())
            })?;
            row = CsvRow::Plain("");
            names
        } else {
            // This row is data as well, and still in `row` below.
            let n = row.each(sep, |_, _| Ok(()))?;
            (0..n).map(Table::auto_column_name).collect()
        };

        if let Some((name, _)) = types.iter().find(|(name, _)| !names.contains(name)) {
            return Err(format!("read_csv: types= names the column `{name}`, and the file has {}", names.join(", ")));
        }
        let kinds: Vec<CsvType> =
            names.iter().map(|name| types.iter().find(|(n, _)| n == name).map_or(*every, |(_, kind)| *kind)).collect();

        // Cheap upper-bound row estimate (count remaining newlines) so the
        // per-column `Vec`s are sized once instead of repeatedly doubling.
        let row_estimate = text.as_bytes().iter().filter(|&&b| b == b'\n').count();
        let mut columns: Vec<Column> = kinds
            .iter()
            .map(|kind| match kind {
                CsvType::Text => Column::Str(Vec::with_capacity(row_estimate)),
                _ => Column::Num(Vec::with_capacity(row_estimate).into()),
            })
            .collect();
        // Per column, the first cell that loses digits as a number.
        let mut lost: Vec<Option<String>> = vec![None; names.len()];
        // Per column, the gap cells (row, original text) read as NaN so far.
        // Kept so a column that turns out to be text gets them back verbatim.
        let mut gaps: Vec<Vec<(usize, Cow<str>)>> = vec![Vec::new(); names.len()];

        let mut first = !headers;
        loop {
            if !std::mem::take(&mut first) {
                match lines.next()? {
                    Some(next) => row = next,
                    None => break,
                }
            }
            let n = row.each(sep, |i, field| {
                let Some(col) = columns.get_mut(i) else {
                    return Err(format!(
                        "read_csv: a row has more fields than the header's {}",
                        names.len()
                    ));
                };
                let wrong = |what: &str| Err(format!("read_csv: line {}, column `{}`: {what}", lines.began, names[i]));
                match col {
                    Column::Num(nums) if kinds[i] == CsvType::Bool => match field.to_ascii_lowercase().as_str() {
                        "true" | "1" => nums.push(1.0),
                        "false" | "0" => nums.push(0.0),
                        "" => return wrong("a \"bool\" column has no empty cells"),
                        _ => return wrong(&format!("`{field}` is not true, false, 1 or 0")),
                    },
                    Column::Num(nums) => match normalize_decimal(&field, decimal).parse::<f64>() {
                        Ok(v) => {
                            nums.push(v);
                            if lost[i].is_none() && loses_digits(&field) {
                                lost[i] = Some(field.into_owned());
                            }
                        }
                        Err(_) if is_gap(&field) => {
                            gaps[i].push((nums.len(), field));
                            nums.push(f64::NAN);
                        }
                        Err(_) if kinds[i] == CsvType::Number => return wrong(&format!("`{field}` is not a number")),
                        Err(_) => {
                            // First non-numeric cell in this column: it is
                            // text for the whole file, and the cells so far
                            // are read again (`007` is not `7`).
                            let mut strs = written(i, nums.len())?;
                            strs.push(field.into_owned());
                            *col = Column::Str(strs);
                        }
                    },
                    Column::Str(strs) => strs.push(field.into_owned()),
                }
                Ok(())
            })?;
            if n != names.len() {
                return Err(format!(
                    "read_csv: a row has {n} field{}, the header has {}",
                    if n == 1 { "" } else { "s" },
                    names.len()
                ));
            }
        }
        // A column with no number at all is not a numeric column with gaps.
        for ((col, gaps), kind) in columns.iter_mut().zip(&gaps).zip(&kinds) {
            let Column::Num(nums) = col else { continue };
            if *kind == CsvType::Bool {
                nums.mark_logical(true);
            } else if *kind == CsvType::Auto && !gaps.is_empty() && gaps.len() == nums.len() {
                *col = Column::Str(gaps.iter().map(|(_, s)| s.to_string()).collect());
            }
        }
        let lost = names
            .iter()
            .zip(lost)
            .zip(columns.iter().zip(&kinds))
            .filter(|(_, (col, kind))| matches!(col, Column::Num(_)) && **kind == CsvType::Auto)
            .filter_map(|((name, cell), _)| Some((name.clone(), cell?)))
            .collect();
        Ok((Table::from_columns(names.into_iter().zip(columns).collect())?, lost))
    }

    /// Writes straight into one growing buffer rather than the previous
    /// per-row `Vec<String>` + `.join(",")` (two throwaway allocations per
    /// row on top of the per-cell ones) — same "stop allocating what you're
    /// about to discard" fix as `from_csv`'s own rewrite.
    pub fn to_csv(&self) -> String {
        // Rough capacity estimate (8 bytes/cell) so the buffer isn't
        // repeatedly doubled+copied while writing a large table.
        let mut out = String::with_capacity(self.nrows() * self.ncols() * 8 + 32);
        for (i, name) in self.column_names().into_iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            push_csv_text(&mut out, name);
        }
        out.push('\n');
        for row in 0..self.nrows() {
            for (i, (_, c)) in self.columns.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                match c {
                    Column::Num(v) => out.push_str(&fmt_num_exact(v[row])),
                    // An empty line would be read as no row at all.
                    Column::Str(v) if v[row].is_empty() && self.columns.len() == 1 => out.push_str("\"\""),
                    Column::Str(v) => push_csv_text(&mut out, &v[row]),
                }
            }
            out.push('\n');
        }
        out
    }

    pub fn summary(&self) -> String {
        format!("table({} rows x {} cols: {})", self.nrows(), self.ncols(), self.column_names().join(", "))
    }

    /// Renders the table as an aligned, human-readable grid — column
    /// headers, a header separator rule, then one row per line — this is
    /// what `print(table)`/`disp(table)` actually shows now (via
    /// `display_value`'s `Value::Table` arm in `lib.rs`), replacing the
    /// old one-line `summary()` (which is still available on its own for
    /// callers that want the compact form). Numeric columns right-align
    /// (values line up on the ones place, matching every spreadsheet/`R`/
    /// pandas convention); text columns left-align (matches how prose
    /// reads). Plain ASCII (`-` rule, two-space gutters) rather than Unicode
    /// box-drawing characters — this file has a standing mojibake hazard
    /// with multi-byte characters (see `display_value`'s `Vec`/`Mat`
    /// truncation markers elsewhere in this crate, which already got
    /// mangled that way), so new code sticks to ASCII rather than risk
    /// adding another instance.
    ///
    /// Large tables truncate to the first `MAX_DISPLAY_ROWS` rows plus a
    /// trailing `"... N more rows (M total)"` note — the same "bounded
    /// prefix + summary trailer" shape `display_value`'s own `Vec`/`Mask`/
    /// `CVec`/`Signal` truncation already uses for oversized values, just
    /// sized to a table's natural unit (rows, not elements).
    pub fn render_terminal(&self) -> String {
        use qu_fonts::width::text_columns;
        const MAX_DISPLAY_ROWS: usize = 20;

        if self.ncols() == 0 {
            return "table(0 rows x 0 cols)".to_string();
        }

        let nrows = self.nrows();
        let shown = nrows.min(MAX_DISPLAY_ROWS);
        let is_numeric: Vec<bool> = self.columns.iter().map(|(_, c)| matches!(c, Column::Num(_))).collect();

        // Cell text for just the rows actually shown — no point formatting
        // rows that get truncated away below.
        let cells: Vec<Vec<String>> = self
            .columns
            .iter()
            .map(|(_, c)| match c {
                Column::Num(v) => (0..shown).map(|r| v.shown(r)).collect(),
                Column::Str(v) => v[..shown].to_vec(),
            })
            .collect();

        let headers = self.column_names();
        let widths: Vec<usize> = (0..self.ncols())
            .map(|i| cells[i].iter().map(|s| text_columns(s)).max().unwrap_or(0).max(text_columns(headers[i])))
            .collect();

        // A Chinese character takes two columns, the mark over a letter none.
        fn pad(s: &str, width: usize, right: bool) -> String {
            let gap = " ".repeat(width.saturating_sub(text_columns(s)));
            if right {
                gap + s
            } else {
                s.to_string() + &gap
            }
        }

        let mut out = String::new();
        for (i, h) in headers.iter().enumerate() {
            if i > 0 {
                out.push_str("  ");
            }
            out.push_str(&pad(h, widths[i], is_numeric[i]));
        }
        out.push('\n');
        for (i, w) in widths.iter().enumerate() {
            if i > 0 {
                out.push_str("  ");
            }
            out.push_str(&"-".repeat(*w));
        }
        for row in 0..shown {
            out.push('\n');
            for (i, w) in widths.iter().enumerate() {
                if i > 0 {
                    out.push_str("  ");
                }
                out.push_str(&pad(&cells[i][row], *w, is_numeric[i]));
            }
        }
        if nrows > shown {
            let remaining = nrows - shown;
            let _ = write!(out, "\n... {remaining} more row{} ({nrows} total)", if remaining == 1 { "" } else { "s" });
        }
        out
    }

    /// Renders the table as a complete, standalone LaTeX `tabular`
    /// environment — `tex(table)`/`printtex(table)`'s table-shaped
    /// counterpart to `display_value_tex`'s `$...$`-wrapped math snippet in
    /// `lib.rs` (a `tabular` environment isn't valid inside inline math
    /// mode, so a `Table` gets its own shape there instead of being forced
    /// into the `$...$` wrapper every other value uses — see that
    /// function's `Value::Table` early-return).
    ///
    /// Column alignment mirrors `render_terminal`'s own rule: numeric
    /// columns right-aligned (`r`), text columns left-aligned (`l`), so the
    /// generated `{rl...}` spec always has exactly one letter per column.
    /// Every header and cell goes through `tex_escape_cell`, so a column
    /// named e.g. `a_b` or a cell containing `%`/`&`/`$`/`_`/`#`/`^`/`~`/a
    /// backslash compiles instead of silently breaking the LaTeX build.
    /// Header names, formatted cells row-by-row, and which columns are
    /// numeric (right-aligns in a report the same way `to_tex` already
    /// right-aligns a `Column::Num`) -- the shared conversion point for
    /// anything that wants this table's DATA without also wanting
    /// `to_tex`'s own fixed `tabular` shape. `report_builder::TableData`
    /// is the reason this exists: a report's table needs a caption, a
    /// label and (via the emitter it is headed to) a float wrapper that
    /// `to_tex` has no way to add, so it builds its own `tabular` from
    /// this instead of from a re-parsed `to_tex()` string.
    pub fn to_cells(&self) -> (Vec<String>, Vec<Vec<String>>, Vec<bool>) {
        let headers: Vec<String> = self.column_names().iter().map(|s| s.to_string()).collect();
        let numeric: Vec<bool> = self.columns.iter().map(|(_, c)| matches!(c, Column::Num(_))).collect();
        let rows: Vec<Vec<String>> = (0..self.nrows())
            .map(|row| {
                self.columns
                    .iter()
                    .map(|(_, c)| match c {
                        Column::Num(v) => v.shown(row),
                        Column::Str(v) => v[row].clone(),
                    })
                    .collect()
            })
            .collect();
        (headers, rows, numeric)
    }

    pub fn to_tex(&self) -> String {
        let align: String = self
            .columns
            .iter()
            .map(|(_, c)| if matches!(c, Column::Num(_)) { 'r' } else { 'l' })
            .collect();
        let headers: Vec<String> = self.column_names().iter().map(|h| tex_escape_cell(h)).collect();

        let mut out = String::new();
        let _ = writeln!(out, "\\begin{{tabular}}{{{align}}}");
        out.push_str("\\hline\n");
        let _ = writeln!(out, "{} \\\\", headers.join(" & "));
        out.push_str("\\hline\n");
        for row in 0..self.nrows() {
            let cells: Vec<String> = self
                .columns
                .iter()
                .map(|(_, c)| {
                    let s = match c {
                        Column::Num(v) => v.shown(row),
                        Column::Str(v) => v[row].clone(),
                    };
                    tex_escape_cell(&s)
                })
                .collect();
            let _ = writeln!(out, "{} \\\\", cells.join(" & "));
        }
        out.push_str("\\hline\n");
        out.push_str("\\end{tabular}");
        out
    }
}

/// Escapes LaTeX's special characters in a header/cell string so a column
/// named e.g. `a_b` or a cell containing `%`/`&`/`$`/`#`/`~`/`^`/a literal
/// backslash renders as that literal text instead of being interpreted as
/// LaTeX markup (or, worse, breaking the compile outright — an unescaped
/// `_`/`&`/`%` inside `tabular` is a hard LaTeX error, not just a cosmetic
/// glitch). Order matters: backslash is escaped first, so the backslashes
/// introduced by escaping every other character are never themselves
/// re-escaped on a second pass (this function only makes one pass, so this
/// just documents why `\\` isn't handled by prefixing the others' own
/// replacement backslash).
fn tex_escape_cell(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\textbackslash{}"),
            '{' => out.push_str("\\{"),
            '}' => out.push_str("\\}"),
            '$' => out.push_str("\\$"),
            '&' => out.push_str("\\&"),
            '#' => out.push_str("\\#"),
            '%' => out.push_str("\\%"),
            '_' => out.push_str("\\_"),
            '^' => out.push_str("\\textasciicircum{}"),
            '~' => out.push_str("\\textasciitilde{}"),
            other => out.push(other),
        }
    }
    out
}

/// A number as CSV text that reads back to the SAME bits.
///
/// `fmt_num` is the display formatter: six decimals / six significant
/// digits, which is right for a terminal and silently wrong for a file
/// (`write_csv(table(a=[1/3]))` used to write 0.333333). Here: whole
/// numbers below 1e15 print as plain integers exactly as before (3 stays
/// 3), everything else prints with Rust's shortest round-trip digits,
/// switching to the `e` form outside [1e-4, 1e16) so 5e-324 is not written
/// as 324 digits. -0.0 keeps its sign. Non-finite values keep the display
/// spelling the reader already understands.
fn fmt_num_exact(n: f64) -> String {
    if !n.is_finite() {
        return crate::fmt_num(n);
    }
    if n == 0.0 {
        return if n.is_sign_negative() { "-0".to_string() } else { "0".to_string() };
    }
    if n.fract() == 0.0 && n.abs() < 1e15 {
        return format!("{}", n as i64);
    }
    let a = n.abs();
    if a < 1e-4 || a >= 1e16 {
        format!("{n:e}")
    } else {
        format!("{n}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Table {
        Table::from_columns(vec![
            ("group".to_string(), Column::Str(vec!["a".into(), "a".into(), "b".into(), "b".into()])),
            ("value".to_string(), Column::Num(vec![1.0, 3.0, 10.0, 20.0].into())),
        ])
        .unwrap()
    }

    #[test]
    fn csv_round_trip_is_bit_exact() {
        let vals = vec![
            1.0 / 3.0, 1e-300, 123456789.123456789, 5e-324, -0.0, 9007199254740992.0,
            -9007199254740991.0, 0.5, 3.0, -2.5e-7, 1.7976931348623157e308, 0.1 + 0.2,
            1e15, 1e16, 123456789012345680.0, f64::MIN_POSITIVE,
        ];
        let t = Table::from_columns(vec![("a".to_string(), Column::Num(vals.clone().into()))]).unwrap();
        let text = t.to_csv();
        let back = Table::from_csv(&text).unwrap();
        let Some(Column::Num(got)) = back.col("a") else { panic!("not numeric: {text}") };
        for (x, y) in vals.iter().zip(got.iter()) {
            assert_eq!(x.to_bits(), y.to_bits(), "{x:e} came back as {y:e}
{text}");
        }
        // values that already printed exactly are unchanged
        assert!(text.contains("
0.5
") && text.contains("
3
"), "{text}");
    }

    #[test]
    fn rejects_mismatched_column_lengths() {
        let err = Table::from_columns(vec![
            ("a".to_string(), Column::Num(vec![1.0, 2.0].into())),
            ("b".to_string(), Column::Num(vec![1.0].into())),
        ])
        .unwrap_err();
        assert!(err.contains("b"));
    }

    #[test]
    fn filter_mask_keeps_matching_rows_in_every_column() {
        let t = sample();
        let filtered = t.filter_mask(&[true, false, true, false]).unwrap();
        assert_eq!(filtered.nrows(), 2);
        assert_eq!(filtered.col_num("value").unwrap(), &[1.0, 10.0]);
        assert_eq!(filtered.col_as_strings("group").unwrap(), vec!["a", "b"]);
    }

    #[test]
    fn drop_removes_named_column_and_keeps_others() {
        let t = sample();
        let dropped = t.drop(&["group".to_string()]).unwrap();
        assert_eq!(dropped.column_names(), vec!["value"]);
        assert_eq!(dropped.col_num("value").unwrap(), t.col_num("value").unwrap());
    }

    #[test]
    fn drop_multiple_columns_at_once() {
        let t = Table::from_columns(vec![
            ("a".to_string(), Column::Num(vec![1.0, 2.0].into())),
            ("b".to_string(), Column::Num(vec![3.0, 4.0].into())),
            ("c".to_string(), Column::Num(vec![5.0, 6.0].into())),
        ])
        .unwrap();
        let dropped = t.drop(&["a".to_string(), "c".to_string()]).unwrap();
        assert_eq!(dropped.column_names(), vec!["b"]);
    }

    #[test]
    fn drop_unknown_column_is_a_clear_error() {
        let t = sample();
        let err = t.drop(&["nope".to_string()]).unwrap_err();
        assert!(err.contains("nope"));
        assert!(err.contains("group"));
    }

    #[test]
    fn csv_round_trip_preserves_numeric_and_text_columns() {
        let t = sample();
        let csv = t.to_csv();
        let parsed = Table::from_csv(&csv).unwrap();
        assert_eq!(parsed.col_num("value").unwrap(), t.col_num("value").unwrap());
        assert_eq!(parsed.col_as_strings("group").unwrap(), t.col_as_strings("group").unwrap());
    }

    #[test]
    fn csv_column_is_text_if_any_row_fails_to_parse_as_a_number() {
        let t = Table::from_csv("a,b\n1,x\n2,3\n").unwrap();
        assert!(matches!(t.col("a"), Some(Column::Num(_))));
        assert!(matches!(t.col("b"), Some(Column::Str(_)))); // "x" forces the whole column to text
    }

    #[test]
    fn csv_gaps_in_a_numeric_column_read_as_nan() {
        let t = Table::from_csv("a,b,c,d\n1,,x,\n,2,NA,\nNA,N/A,3,\n4,#N/A,,\n").unwrap();
        let a = t.col_num("a").unwrap();
        assert_eq!((a[0], a[3]), (1.0, 4.0));
        assert!(a[1].is_nan() && a[2].is_nan());
        assert_eq!(t.col_num("b").unwrap()[1], 2.0);
        // Text columns keep their cells as written, gaps before and after.
        assert_eq!(t.col_as_strings("c").unwrap(), vec!["x", "NA", "3", ""]);
        // Nothing but gaps: not a numeric column.
        assert!(matches!(t.col("d"), Some(Column::Str(_))));
    }

    #[test]
    fn csv_gap_text_is_restored_when_a_column_turns_out_to_be_text() {
        let t = Table::from_csv("a\nNA\n1\nhello\n").unwrap();
        assert_eq!(t.col_as_strings("a").unwrap(), vec!["NA", "1", "hello"]);
    }

    #[test]
    fn csv_headers_false_auto_names_columns_and_keeps_first_line_as_data() {
        let t = Table::from_csv_opts("1,2,3\n4,5,6\n", false, ",", ".").unwrap();
        assert_eq!(t.column_names(), vec!["col1", "col2", "col3"]);
        assert_eq!(t.nrows(), 2);
        assert_eq!(t.col_num("col1").unwrap(), &[1.0, 4.0]);
        assert_eq!(t.col_num("col3").unwrap(), &[3.0, 6.0]);
    }

    #[test]
    fn csv_custom_sep_splits_fields_on_semicolon() {
        let t = Table::from_csv_opts("a;b\n1;2\n3;4\n", true, ";", ".").unwrap();
        assert_eq!(t.column_names(), vec!["a", "b"]);
        assert_eq!(t.col_num("a").unwrap(), &[1.0, 3.0]);
        assert_eq!(t.col_num("b").unwrap(), &[2.0, 4.0]);
    }

    #[test]
    fn csv_comma_decimal_converts_correctly() {
        let t = Table::from_csv_opts("a\n3,14\n2,5\n", true, ";", ",").unwrap();
        assert_eq!(t.col_num("a").unwrap(), &[3.14, 2.5]);
    }

    #[test]
    fn csv_european_sep_and_decimal_combination_end_to_end() {
        // The motivating real-world case: sep=";" (comma is already taken as
        // the decimal mark) + decimal=",".
        let t = Table::from_csv_opts("name;value\nwidget;3,14\ngadget;2,50\n", true, ";", ",").unwrap();
        assert_eq!(t.column_names(), vec!["name", "value"]);
        assert_eq!(t.col_as_strings("name").unwrap(), vec!["widget", "gadget"]);
        assert_eq!(t.col_num("value").unwrap(), &[3.14, 2.5]);
    }

    #[test]
    fn csv_default_options_unchanged_regression() {
        // Same as `csv_round_trip_preserves_numeric_and_text_columns` and
        // `csv_column_is_text_if_any_row_fails_to_parse_as_a_number`, but
        // routed through `from_csv_opts` explicitly with the documented
        // defaults, to pin that `from_csv` really is just this.
        let t = Table::from_csv_opts("a,b\n1,x\n2,3\n", true, ",", ".").unwrap();
        assert!(matches!(t.col("a"), Some(Column::Num(_))));
        assert!(matches!(t.col("b"), Some(Column::Str(_))));
    }

    #[test]
    fn csv_no_implicit_decimal_fallback_falls_back_to_text_column() {
        // With decimal="." (the default), a comma-decimal field ("3,14")
        // does NOT get an implicit second-chance parse as comma-decimal —
        // it's genuinely ambiguous with a thousands separator, so the
        // column correctly falls back to text instead of silently guessing.
        // Uses sep=";" so the field's own comma survives intact instead of
        // being read as a second field.
        let t = Table::from_csv_opts("a\n3,14\n2.5\n", true, ";", ".").unwrap();
        assert!(matches!(t.col("a"), Some(Column::Str(_))));
    }

    #[test]
    fn csv_empty_sep_is_a_clear_error() {
        let err = Table::from_csv_opts("a,b\n1,2\n", true, "", ".").unwrap_err();
        assert!(err.contains("sep"));
    }

    // ---- row index + bracket-indexing model + drop/insert (§ table row
    // index, 2026-08-26) ----

    #[test]
    fn default_index_is_none_and_row_at_matches_row_values() {
        let t = sample();
        assert_eq!(t.index_col_name(), None);
        assert_eq!(t.row_at(1).unwrap(), t.row_values(1));
        assert_eq!(t.row_at(1).unwrap(), vec![
            ("group".to_string(), Cell::Str("a".to_string())),
            ("value".to_string(), Cell::Num(3.0)),
        ]);
    }

    #[test]
    fn row_at_out_of_bounds_is_a_clear_error() {
        let t = sample();
        let err = t.row_at(4).unwrap_err();
        assert!(err.contains('4'));
    }

    #[test]
    fn index_by_sets_a_custom_index_and_rows_by_index_looks_up_by_label() {
        let t = sample().index_by("group").unwrap();
        assert_eq!(t.index_col_name(), Some("group"));
        let rows = t.rows_by_index("group", &Cell::Str("b".to_string())).unwrap();
        assert_eq!(rows, vec![2, 3]);
    }

    #[test]
    fn rows_by_index_returns_every_duplicate_match() {
        // Confirmed with Ahmed, 2026-08-26: duplicate index values are
        // explicitly allowed (same as pandas) — every matching row comes
        // back, not just the first, and not an error.
        let t = sample().index_by("group").unwrap();
        let rows_a = t.rows_by_index("group", &Cell::Str("a".to_string())).unwrap();
        assert_eq!(rows_a, vec![0, 1]);
    }

    #[test]
    fn rows_by_index_unknown_label_is_a_clear_error() {
        let t = sample().index_by("group").unwrap();
        let err = t.rows_by_index("group", &Cell::Str("z".to_string())).unwrap_err();
        assert!(err.contains('z'));
    }

    #[test]
    fn rows_by_index_type_mismatch_is_a_clear_error_not_a_silent_no_match() {
        let t = sample().index_by("group").unwrap();
        let err = t.rows_by_index("group", &Cell::Num(1.0)).unwrap_err();
        assert!(err.contains("numeric") || err.contains("valid lookup key"));
    }

    #[test]
    fn index_by_unknown_column_is_a_clear_error() {
        let err = sample().index_by("nope").unwrap_err();
        assert!(err.contains("nope"));
    }

    #[test]
    fn reset_index_clears_a_custom_index_back_to_default() {
        let t = sample().index_by("group").unwrap();
        assert_eq!(t.index_col_name(), Some("group"));
        let t2 = t.reset_index();
        assert_eq!(t2.index_col_name(), None);
    }

    #[test]
    fn drop_row_removes_only_that_row_and_keeps_others_in_order() {
        let t = sample();
        let dropped = t.drop_row(&[1]).unwrap();
        assert_eq!(dropped.nrows(), 3);
        assert_eq!(dropped.col_num("value").unwrap(), &[1.0, 10.0, 20.0]);
        assert_eq!(dropped.col_as_strings("group").unwrap(), vec!["a", "b", "b"]);
        // original untouched
        assert_eq!(t.nrows(), 4);
    }

    #[test]
    fn drop_row_multi_removes_every_named_row_and_keeps_order() {
        let t = sample();
        // sample() has 4 rows (value 1, 3, 10, 20 / group a, a, b, b);
        // drop rows 0 and 2, out of order in the list.
        let dropped = t.drop_row(&[2, 0]).unwrap();
        assert_eq!(dropped.nrows(), 2);
        assert_eq!(dropped.col_num("value").unwrap(), &[3.0, 20.0]);
        assert_eq!(dropped.col_as_strings("group").unwrap(), vec!["a", "b"]);
        // original untouched
        assert_eq!(t.nrows(), 4);
    }

    #[test]
    fn drop_row_out_of_bounds_is_a_clear_error() {
        let t = sample();
        let err = t.drop_row(&[10]).unwrap_err();
        assert!(err.contains("10"));
    }

    #[test]
    fn drop_row_multi_out_of_bounds_names_the_bad_index_and_drops_nothing() {
        let t = sample();
        let err = t.drop_row(&[1, 99]).unwrap_err();
        assert!(err.contains("99"));
        // original untouched (nothing partially applied)
        assert_eq!(t.nrows(), 4);
    }

    #[test]
    fn insert_column_appends_by_default_and_does_not_mutate_original() {
        let t = sample();
        let t2 = t.insert_column("flag", Column::Num(vec![1.0, 0.0, 1.0, 0.0].into()), None).unwrap();
        assert_eq!(t2.column_names(), vec!["group", "value", "flag"]);
        assert_eq!(t2.col_num("flag").unwrap(), &[1.0, 0.0, 1.0, 0.0]);
        // original untouched
        assert_eq!(t.column_names(), vec!["group", "value"]);
    }

    #[test]
    fn insert_column_at_explicit_position() {
        let t = sample();
        let t2 = t.insert_column("first", Column::Num(vec![9.0, 9.0, 9.0, 9.0].into()), Some(0)).unwrap();
        assert_eq!(t2.column_names(), vec!["first", "group", "value"]);
    }

    #[test]
    fn insert_column_wrong_length_is_a_clear_error() {
        let t = sample();
        let err = t.insert_column("bad", Column::Num(vec![1.0].into()), None).unwrap_err();
        assert!(err.contains("bad"));
    }

    #[test]
    fn insert_column_duplicate_name_is_a_clear_error() {
        let t = sample();
        let err = t.insert_column("value", Column::Num(vec![1.0, 2.0, 3.0, 4.0].into()), None).unwrap_err();
        assert!(err.contains("value"));
    }

    #[test]
    fn insert_row_inserts_at_position_and_does_not_mutate_original() {
        let t = sample();
        let t2 = t
            .insert_row(1, &[
                ("group".to_string(), Cell::Str("x".to_string())),
                ("value".to_string(), Cell::Num(99.0)),
            ])
            .unwrap();
        assert_eq!(t2.nrows(), 5);
        assert_eq!(t2.col_num("value").unwrap(), &[1.0, 99.0, 3.0, 10.0, 20.0]);
        assert_eq!(t2.col_as_strings("group").unwrap(), vec!["a", "x", "a", "b", "b"]);
        // original untouched
        assert_eq!(t.nrows(), 4);
    }

    #[test]
    fn insert_row_append_at_nrows() {
        let t = sample();
        let n = t.nrows();
        let t2 = t
            .insert_row(n, &[
                ("group".to_string(), Cell::Str("c".to_string())),
                ("value".to_string(), Cell::Num(42.0)),
            ])
            .unwrap();
        assert_eq!(t2.nrows(), 5);
        assert_eq!(t2.col_num("value").unwrap()[4], 42.0);
    }

    #[test]
    fn insert_row_missing_field_is_a_clear_error() {
        let t = sample();
        let err = t.insert_row(0, &[("group".to_string(), Cell::Str("x".to_string()))]).unwrap_err();
        assert!(err.contains("value"));
    }

    #[test]
    fn insert_row_out_of_bounds_is_a_clear_error() {
        let t = sample();
        let err = t
            .insert_row(99, &[
                ("group".to_string(), Cell::Str("x".to_string())),
                ("value".to_string(), Cell::Num(1.0)),
            ])
            .unwrap_err();
        assert!(err.contains("99"));
    }

    // ---- render_terminal / to_tex (§ real table rendering, 2026-08-26) ----

    #[test]
    fn render_terminal_aligns_headers_and_columns_numeric_right_text_left() {
        let t = sample(); // columns: group (Str: a,a,b,b), value (Num: 1,3,10,20)
        let out = t.render_terminal();
        let lines: Vec<&str> = out.lines().collect();
        // header, separator, 4 data rows, no truncation note
        assert_eq!(lines.len(), 6);
        assert_eq!(lines[0], "group  value");
        assert_eq!(lines[1], "-----  -----");
        // text left-aligned (no leading pad needed here since "group"/"a" are
        // already the same effective width), numeric right-aligned against
        // the "value" header's own width
        assert_eq!(lines[2], "a          1");
        assert_eq!(lines[3], "a          3");
        assert_eq!(lines[4], "b         10");
        assert_eq!(lines[5], "b         20");
    }

    #[test]
    fn render_terminal_right_aligns_numeric_widths_against_widest_value() {
        let t = Table::from_columns(vec![
            ("n".to_string(), Column::Num(vec![1.0, 22.0, 333.0].into())),
        ])
        .unwrap();
        let out = t.render_terminal();
        let lines: Vec<&str> = out.lines().collect();
        assert_eq!(lines[0], "  n");
        assert_eq!(lines[1], "---");
        assert_eq!(lines[2], "  1");
        assert_eq!(lines[3], " 22");
        assert_eq!(lines[4], "333");
    }

    #[test]
    fn render_terminal_truncates_large_tables_with_a_trailing_count() {
        let n: Vec<f64> = (0..25).map(|i| i as f64).collect();
        let t = Table::from_columns(vec![("n".to_string(), Column::Num(n.into()))]).unwrap();
        let out = t.render_terminal();
        let lines: Vec<&str> = out.lines().collect();
        // header + separator + 20 shown rows + 1 trailing note line
        assert_eq!(lines.len(), 23);
        assert_eq!(lines[22], "... 5 more rows (25 total)");
    }

    #[test]
    fn render_terminal_singular_more_row_message() {
        let n: Vec<f64> = (0..21).map(|i| i as f64).collect();
        let t = Table::from_columns(vec![("n".to_string(), Column::Num(n.into()))]).unwrap();
        let out = t.render_terminal();
        assert!(out.ends_with("... 1 more row (21 total)"));
    }

    #[test]
    fn render_terminal_small_table_has_no_truncation_note() {
        let t = sample();
        assert!(!t.render_terminal().contains("more row"));
    }

    #[test]
    fn render_terminal_empty_table_shows_a_placeholder() {
        let t = Table::from_columns(vec![]).unwrap();
        assert_eq!(t.render_terminal(), "table(0 rows x 0 cols)");
    }

    #[test]
    fn tex_escape_cell_handles_every_special_character() {
        assert_eq!(tex_escape_cell("a_b"), "a\\_b");
        assert_eq!(tex_escape_cell("50%"), "50\\%");
        assert_eq!(tex_escape_cell("a&b"), "a\\&b");
        assert_eq!(tex_escape_cell("$5"), "\\$5");
        assert_eq!(tex_escape_cell("#1"), "\\#1");
        assert_eq!(tex_escape_cell("a^b"), "a\\textasciicircum{}b");
        assert_eq!(tex_escape_cell("a~b"), "a\\textasciitilde{}b");
        assert_eq!(tex_escape_cell("a\\b"), "a\\textbackslash{}b");
        assert_eq!(tex_escape_cell("plain"), "plain");
    }

    #[test]
    fn to_tex_produces_a_balanced_tabular_with_correct_column_count_and_alignment() {
        let t = sample(); // group: Str, value: Num
        let tex = t.to_tex();
        assert!(tex.starts_with("\\begin{tabular}{lr}\n"));
        assert!(tex.trim_end().ends_with("\\end{tabular}"));
        assert_eq!(tex.matches("\\begin{tabular}").count(), 1);
        assert_eq!(tex.matches("\\end{tabular}").count(), 1);
        // header + hline + 4 data rows + hline, each data/header row ends "\\"
        let body_lines: Vec<&str> = tex.lines().collect();
        assert_eq!(body_lines[0], "\\begin{tabular}{lr}");
        assert_eq!(body_lines[1], "\\hline");
        assert_eq!(body_lines[2], "group & value \\\\");
        assert_eq!(body_lines[3], "\\hline");
        assert_eq!(body_lines[4], "a & 1 \\\\");
        assert_eq!(body_lines[5], "a & 3 \\\\");
        assert_eq!(body_lines[6], "b & 10 \\\\");
        assert_eq!(body_lines[7], "b & 20 \\\\");
        assert_eq!(body_lines[8], "\\hline");
        assert_eq!(body_lines[9], "\\end{tabular}");
    }

    #[test]
    fn to_tex_escapes_a_special_char_in_the_column_name_and_in_cell_content() {
        let t = Table::from_columns(vec![
            ("a_b".to_string(), Column::Str(vec!["50%".to_string(), "x&y".to_string()])),
        ])
        .unwrap();
        let tex = t.to_tex();
        assert!(tex.contains("a\\_b"));
        assert!(tex.contains("50\\%"));
        assert!(tex.contains("x\\&y"));
        // and the raw, dangerous characters must NOT survive unescaped
        assert!(!tex.contains("a_b \\\\")); // header line unescaped would look like this
        assert!(!tex.contains("50% \\\\"));
    }

    #[test]
    fn to_tex_column_count_in_spec_matches_actual_column_count() {
        let t = Table::from_columns(vec![
            ("a".to_string(), Column::Num(vec![1.0].into())),
            ("b".to_string(), Column::Str(vec!["x".to_string()])),
            ("c".to_string(), Column::Num(vec![2.0].into())),
        ])
        .unwrap();
        let tex = t.to_tex();
        let spec_line = tex.lines().next().unwrap();
        let spec = spec_line.trim_start_matches("\\begin{tabular}{").trim_end_matches('}');
        assert_eq!(spec.len(), t.ncols());
        assert_eq!(spec, "rlr");
    }
}
