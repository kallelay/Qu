//! Which arguments a builtin takes by place and which by name.
//!
//! The handbook writes `savgol(x, window, [order=2])`. Some builtins look for
//! `order=` by name, others take it as the third argument, and the reader
//! cannot see which. So `savgol(x, 5, order=3)` works either way: a name the
//! builtin does not look for is put in its place before the call.
//!
//! `param_names.txt` is written by `tools/gen_param_names.qu` from what the
//! builtins really looked for (`note_reads`) and the call forms of the
//! handbook. A builtin or a name that is not in it is left alone.

use super::{ArgReads, Value, UNIVERSAL_KEYS};
use std::collections::HashMap;
use std::sync::OnceLock;

const TABLE: &str = include_str!("param_names.txt");

struct Params {
    /// Was run, so `options` is what it looks for.
    known: bool,
    /// The arguments of each call form, in order.
    forms: Vec<Vec<&'static str>>,
    /// Looked for by name; `*` when the names are the caller's own.
    options: Vec<&'static str>,
    /// Other names in its row of the handbook.
    mentioned: Vec<&'static str>,
}

fn of(f: &str) -> Option<&'static Params> {
    static MAP: OnceLock<HashMap<&'static str, Params>> = OnceLock::new();
    MAP.get_or_init(|| {
        let words = |s: &'static str| s.split_whitespace().collect::<Vec<_>>();
        TABLE
            .lines()
            .filter(|l| !l.starts_with('#'))
            .map(|l| {
                let mut cell = l.split('\t');
                let mut next = || cell.next().unwrap_or("");
                let (name, high) = (next(), next());
                let forms = next().split(" / ").map(words).filter(|f| !f.is_empty()).collect();
                (name, Params { known: high != "?", forms, options: words(next()), mentioned: words(next()) })
            })
            .collect()
    })
    .get(f)
}

impl Params {
    /// Documented by this name, and taken by place only.
    fn by_place(&self, key: &str) -> bool {
        !self.options.contains(&key) && !UNIVERSAL_KEYS.contains(&key) && self.forms.iter().any(|f| f.contains(&key))
    }
}

/// Is `key=` an argument of `f` that `place` puts in its place?
pub(crate) fn by_place(f: &str, key: &str) -> bool {
    of(f).is_some_and(|p| p.by_place(key))
}

/// Does `f` take `key=`? `None` when that is not known.
pub(crate) fn takes(f: &str, key: &str) -> Option<bool> {
    let p = of(f)?;
    let named = p.options.contains(&key)
        || p.options.contains(&"*")
        || p.mentioned.contains(&key)
        || UNIVERSAL_KEYS.contains(&key)
        || p.forms.iter().any(|f| f.contains(&key));
    (named || p.known).then_some(named)
}

/// `y = [zeros(60); ones(60)]` is a matrix of two rows. A model that reads it
/// as 120 values in a row trains on 0, 1, 0, 1, ... and says nothing.
pub(crate) fn scrambled_target(f: &str, args: &[Value]) -> Option<String> {
    if !args.iter().any(|a| matches!(a, Value::Mat(_))) {
        return None;
    }
    // The two arguments that belong together, row by row.
    let pair = |form: &Vec<&'static str>| {
        (1..form.len()).find(|&i| {
            matches!((form[i - 1], form[i]), ("X" | "x", "y" | "labels") | ("actual", "predicted" | "score" | "scores"))
        })
    };
    let (at, names) = of(f)?.forms.iter().find_map(|form| pair(form).map(|i| (i - 1, [form[i - 1], form[i]])))?;
    let sides = [args.get(at)?, args.get(at + 1)?];
    let alike = names[0] == "actual";
    let rows_of = |v: &Value| match v {
        Value::Mat(x) => Some(x.rows()),
        Value::Table(t) => Some(t.nrows()),
        Value::Vec(x) => Some(x.len()),
        Value::List(x) => Some(x.len()),
        _ => None,
    };
    let stacked = |bad: usize| {
        let Value::Mat(y) = sides[bad] else { return None };
        let ((r, c), rows) = (y.shape(), rows_of(sides[1 - bad])?);
        (r > 1 && c > 1 && r != rows && r * c == rows).then_some((bad, r, c, rows))
    };
    let (bad, r, c, rows) = stacked(1).or_else(|| if alike { stacked(0) } else { None })?;
    let what = if alike { format!("of the {rows} in `{}`", names[1 - bad]) } else { format!("of the {rows} rows of {}", names[0]) };
    Some(format!(
        "{f}: `{}` is a {r} by {c} matrix, not one value for each {what}. \
         `[a; b]` stacks vectors as rows; to put them one after the other write `[a, b]`",
        names[bad]
    ))
}

/// `y = ["cat", "dog", ...]`: the models count with numbers.
pub(crate) fn text_target(f: &str, args: &[Value]) -> Option<String> {
    let at = of(f)?.forms.iter().find_map(|form| form.windows(2).position(|w| w == ["X", "y"]))? + 1;
    let Some(Value::List(y)) = args.get(at) else { return None };
    if !y.iter().any(|v| matches!(v, Value::Str(_))) {
        return None;
    }
    Some(format!(
        "{f}: `y` holds text, and each class must be a number here. Write `c = label_encode(y)` and use `c.codes` as `y`; `label_decode(model.predict(X), c.classes)` gives the names back"
    ))
}

/// A target of one row for data of many rows: the network layers would take
/// the whole row for every sample.
pub(crate) fn target_in_a_row(f: &str, args: &mut [Value]) {
    let at = match f {
        "quick_mlp" => 0,
        "fit" => 1,
        _ => return,
    };
    let rows = match args.get(at) {
        Some(Value::Mat(x)) => x.rows(),
        Some(Value::Table(t)) => t.nrows(),
        Some(Value::Vec(x)) => x.len(),
        _ => return,
    };
    if let Some(Value::Mat(y)) = args.get(at + 1) {
        if rows > 1 && y.shape() == (1, rows) {
            args[at + 1] = Value::Vec(std::sync::Arc::new(y.as_slice().to_vec()));
        }
    }
}

/// `axis` or `dim`, when the handbook gives it a place among the arguments.
pub(crate) fn placed_axis(f: &str) -> Option<&'static str> {
    ["dim", "axis"].into_iter().find(|n| of(f).is_some_and(|p| p.forms.iter().any(|form| form.contains(n))))
}

/// Does `f` read `key=`, or its row in the handbook speak of it? Also true
/// for what is not in the table.
pub(crate) fn mentions(f: &str, key: &str) -> bool {
    of(f).is_none_or(|p| [&p.options, &p.mentioned].iter().any(|names| names.contains(&key) || names.contains(&"*")))
}

/// The name of argument `idx`, when the forms of the call agree on it.
pub(crate) fn name_at(f: &str, idx: usize) -> Option<&'static str> {
    let mut names = of(f)?.forms.iter().filter_map(|form| form.get(idx)).filter(|n| **n != "_");
    let first = names.next()?;
    names.all(|n| n == first).then_some(*first)
}

/// Is `f` in the table?
pub(crate) fn known(f: &str) -> bool {
    of(f).is_some()
}

/// Are the names in a call of `f` the caller's own, like the columns of
/// `table(age=[...])`? Those of `make_optimizer` go to another builtin.
pub(crate) fn own_names(f: &str) -> bool {
    f != "make_optimizer" && of(f).is_some_and(|p| p.options.contains(&"*"))
}

/// Every name `f` can be given, for "did you mean".
pub(crate) fn names<'a>(f: &str) -> impl Iterator<Item = &'a str> {
    let p = of(f);
    let options = p.into_iter().flat_map(|p| p.options.iter());
    let placed = p.into_iter().flat_map(|p| p.forms.iter().flatten());
    options.chain(placed).copied().filter(|n| !matches!(*n, "_" | "*")).map(|n| n as &'a str)
}

fn call(f: &str, form: &[&str]) -> String {
    format!("{}({})", f.replace("::", "."), form.join(", ").replace(" _", " ..."))
}

/// Move `n=5` of `linspace(0, 1, n=5)` to the third argument.
pub(crate) fn place(f: &str, args: &mut Vec<Value>, style: &mut Vec<(String, Value)>) -> Result<(), String> {
    let Some(p) = of(f) else { return Ok(()) };
    let named: Vec<&str> = style.iter().map(|(k, _)| k.as_str()).filter(|k| p.by_place(k)).collect();
    if named.is_empty() {
        return Ok(());
    }
    let given = args.len();
    let mut problem = None;
    let mut end = None;
    // A form that has all the names comes first: its complaint is the useful one.
    let fits = |form: &&Vec<&'static str>| named.iter().all(|k| form.contains(k));
    for form in p.forms.iter().filter(fits).chain(p.forms.iter().filter(|f| !fits(f))) {
        match fill(f, form, given, &named, style) {
            Ok(last) => {
                end = Some((form, last));
                break;
            }
            Err(why) => {
                problem.get_or_insert(why);
            }
        }
    }
    let Some((form, last)) = end else { return Err(problem.unwrap_or_default()) };
    for name in &form[given..=last] {
        if let Some(i) = style.iter().position(|(k, _)| k == name) {
            args.push(style.remove(i).1);
        }
    }
    Ok(())
}

/// The last argument of `form` that `named` reaches, when nothing is missing.
fn fill(f: &str, form: &[&str], given: usize, named: &[&str], style: &[(String, Value)]) -> Result<usize, String> {
    let shown = || call(f, form);
    let mut last = given;
    for (i, k) in named.iter().enumerate() {
        let Some(at) = form.iter().position(|n| n == k) else {
            return Err(format!("{f}: {} has no `{k}`", shown()));
        };
        if at < given {
            return Err(format!("{f}: `{k}` is given twice -- as argument {} and by name; the order is {}", at + 1, shown()));
        }
        if named[..i].contains(k) {
            return Err(format!("{f}: `{k}` is given twice by name"));
        }
        last = last.max(at);
    }
    match form[given..=last].iter().find(|n| !style.iter().any(|(k, _)| k == *n)) {
        Some(missing) if *missing == "_" => Err(format!("{f}: {} needs the arguments before it; the order is {}", quoted(named), shown())),
        Some(missing) => Err(format!("{f}: {} needs `{missing}` too; the order is {}", quoted(named), shown())),
        None => Ok(last),
    }
}

fn quoted(names: &[&str]) -> String {
    names.iter().map(|n| format!("`{n}=`")).collect::<Vec<_>>().join(" and ")
}

/// Debug builds: the table says an argument is taken by place, and the
/// builtin looks for it by name.
#[cfg(debug_assertions)]
pub(crate) fn out_of_date(f: &str, reads: &[String]) -> Option<String> {
    if std::env::var_os("QU_READS_LOG").is_some() {
        return None;
    }
    let key = reads.iter().find(|k| by_place(f, k))?;
    Some(format!("{f} looks for `{key}=`, param_names.txt does not know it -- see tools/gen_param_names.qu"))
}

/// Debug builds with `QU_READS_LOG=<folder>`: what each builtin really looked
/// at, one line per name or position, one file per process.
/// `tools/gen_param_names.qu` makes `param_names.txt` from it.
#[cfg(debug_assertions)]
pub(crate) fn note_reads(f: &str, keys: &[String], reads: ArgReads, worked: bool) {
    use std::io::Write;
    use std::sync::{Mutex, OnceLock};
    static LOG: OnceLock<Option<Mutex<(std::fs::File, std::collections::HashSet<String>)>>> = OnceLock::new();
    let log = LOG.get_or_init(|| {
        let folder = std::env::var_os("QU_READS_LOG")?;
        let file = std::path::Path::new(&folder).join(format!("{}.txt", std::process::id()));
        let file = std::fs::OpenOptions::new().create(true).append(true).open(file).ok()?;
        Some(Mutex::new((file, Default::default())))
    });
    let Some(Ok(mut log)) = log.as_ref().map(|l| l.lock()) else { return };
    let positions = if reads.all { "#all".to_string() } else { format!("#{}", reads.high) };
    // A call that failed may have stopped before it read everything.
    for what in keys.iter().chain(worked.then_some(&positions)) {
        let line = format!("{f}\t{what}\n");
        if !log.1.contains(&line) {
            let _ = log.0.write_all(line.as_bytes());
            log.1.insert(line);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{display_value, Interp};

    fn say(src: &str) -> String {
        let mut it = Interp::new();
        match it.run(&format!("r = {src}")) {
            Ok(_) => display_value(it.get("r").unwrap()),
            Err(e) => format!("error: {}", e.msg),
        }
    }

    #[test]
    fn a_documented_name_works_where_the_builtin_takes_a_place() {
        for (named, placed) in [
            ("linspace(0, 1, n=5)", "linspace(0, 1, 5)"),
            ("linspace(a=0, n=5, b=1)", "linspace(0, 1, 5)"),
            ("zeros(rows=2, cols=3)", "zeros(2, 3)"),
            ("zeros(n=3)", "zeros(3)"),
            ("savgol([1, 4, 2, 6, 3, 8, 5], window=5, order=2)", "savgol([1, 4, 2, 6, 3, 8, 5], 5, 2)"),
            ("medfilt([1, 9, 1, 1], window=3)", "medfilt([1, 9, 1, 1], 3)"),
            ("spectrogram(sin(1 to 256), nfft=64, hop=32, fs=10)", "spectrogram(sin(1 to 256), 64, 32, 10)"),
            // It was one number: neither name was read, and nothing said so.
            ("size(rand(rows=3, cols=2))", "size(rand(3, 2))"),
            ("size(randn(3, cols=2, seed=1))", "size(randn(3, 2, seed=1))"),
            ("abs(x=-3)", "3"),
            ("cat(dim=2, a=[1, 2; 3, 4], b=[5, 6; 7, 8])", "cat(2, [1, 2; 3, 4], [5, 6; 7, 8])"),
            ("flip([1, 2; 3, 4], dim=1)", "flip([1, 2; 3, 4], 1)"),
            ("filter([1, 1], [1], x=[1, 2, 3])", "filter([1, 1], [1], [1, 2, 3])"),
            // Truth values stay truth values on the way.
            ("sum(find(mask=[1, 5, 7] > 2))", "sum(find([1, 5, 7] > 2))"),
            ("1 |> linspace(5, n=2)", "linspace(1, 5, 2)"),
        ] {
            assert_eq!(say(named), say(placed), "{named}");
            assert!(!say(named).starts_with("error"), "{named}: {}", say(named));
        }
    }

    #[test]
    fn a_gap_or_a_double_is_an_error_that_names_the_order() {
        let gap = say("savgol([1, 2, 3], order=2)");
        assert!(gap.contains("`order=` needs `window` too") && gap.contains("savgol(x, window, order)"), "{gap}");
        let double = say("linspace(0, 1, 5, a=2)");
        assert!(double.contains("`a` is given twice -- as argument 1 and by name"), "{double}");
        let unknown = say("linspace(0, 1, points=5)");
        assert!(unknown.contains("linspace reads a, b, n"), "{unknown}");
        let typo = say("rand(3, colls=2)");
        assert!(typo.contains("did you mean `cols=`"), "{typo}");
        let seed = say("fft([1, 2], seed=3)");
        assert!(seed.contains("fft has no `seed=`"), "{seed}");
        for axis in ["upper(\"a\", dim=3)", "linspace(0, 1, 3, axis=1)"] {
            assert!(say(axis).contains("has no `axis=`"), "{axis}: {}", say(axis));
        }
        // An option is still an option.
        assert_eq!(say("mean([1, 2, nan], on_invalid=\"ignore\")"), "1.5");
        assert_eq!(say("mean(x=[1, 2, nan], on_invalid=\"ignore\")"), "1.5");
    }

    #[test]
    fn every_builtin_of_the_handbook_is_in_the_table() {
        let missing: Vec<_> = crate::builtin_docs::BUILTIN_DOCS
            .iter()
            .map(|d| d.name)
            .filter(|n| !TABLE.lines().any(|l| l.split('\t').next() == Some(&n.replace('.', "::"))))
            .collect();
        assert!(missing.is_empty(), "run `qu run tools/gen_param_names.qu` (see its first lines): {missing:?}");
    }
}
