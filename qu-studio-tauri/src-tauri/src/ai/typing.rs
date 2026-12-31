//! Suggestions while typing: which Qu functions the model is told about, what
//! of its answer is shown, and what is thrown away because Qu does not know it.
//!
//! A small model that never saw Qu finishes most lines well once it has some
//! Qu around the cursor. In a nearly empty file it also writes Python; that is
//! what the check is for: a suggestion with an unknown function, name or
//! option, or one that breaks the script, is not shown.

use super::wire::Stop;
use std::path::Path;
use std::sync::Arc;

pub struct Function {
    pub name: String,
    pub signature: String,
    pub summary: String,
    /// Its place among the functions people use most; 0 is the first.
    pub common: Option<u32>,
}

/// Something wrong with a script. Lines and characters (UTF-16) count from 0.
#[derive(Debug, Clone, PartialEq)]
pub struct Problem {
    /// `unknown-function`, `unknown-name`, `unknown-option`; empty for a syntax error.
    pub kind: String,
    pub message: String,
    pub line: usize,
    pub character: usize,
}

/// What Qu knows about itself.
pub trait Language: Send + Sync {
    /// `None` when Qu cannot be asked.
    fn check(&self, text: &str, path: Option<&str>) -> Option<Vec<Problem>>;
    fn functions(&self) -> Arc<Vec<Function>>;
    /// Runs `qu` with these arguments, in `folder` when there is one. An error
    /// is only for a `qu` that cannot be started, or was stopped.
    fn run(&self, _args: &[String], _folder: Option<&Path>, _stop: &Stop) -> Result<Ran, String> {
        Err("Qu cannot be started.".into())
    }
}

#[derive(Debug, Clone)]
pub struct Ran {
    pub ok: bool,
    pub out: String,
    pub errors: String,
}

const LONGEST: usize = 12;

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !is_word(c)).filter(|w| w.starts_with(|c: char| c.is_alphabetic() || c == '_'))
}

/// The line up to the cursor, and the rest of it.
pub fn line_at<'a>(before: &'a str, after: &'a str) -> (&'a str, &'a str) {
    (&before[before.rfind('\n').map_or(0, |i| i + 1)..], &after[..after.find('\n').unwrap_or(after.len())])
}

/// Several lines are offered on an empty line, the rest of the line elsewhere.
pub fn several_lines(before: &str, after: &str) -> bool {
    let (left, right) = line_at(before, after);
    left.trim().is_empty() && right.trim().is_empty()
}

/// Call forms of the functions that begin like the word at the cursor, and of
/// those used just before it, as comments.
pub fn functions_near(before: &str, functions: &[Function]) -> String {
    let find = |n: &str| functions.binary_search_by(|f| f.name.as_str().cmp(n)).ok().map(|i| &functions[i]);
    let start = before.trim_end_matches(is_word).len();
    let begun = &before[start..];
    let mut chosen: Vec<&Function> = Vec::new();
    if begun.chars().count() >= 2 {
        chosen.extend(functions.iter().filter(|f| f.name.starts_with(begun) && !f.name.contains('.')).take(12));
    }
    let mut from = start.saturating_sub(1500);
    while !before.is_char_boundary(from) {
        from += 1;
    }
    let used: Vec<&str> = words(&before[from..start]).collect();
    let mut recent = 0;
    for f in used.iter().rev().filter_map(|w| find(w)) {
        if recent < 14 && !chosen.iter().any(|c| c.name == f.name) {
            chosen.push(f);
            recent += 1;
        }
    }
    if chosen.is_empty() {
        return String::new();
    }
    let list: String = chosen.iter().map(|f| format!("# {}\n", f.signature)).collect();
    format!("# Functions of Qu:\n{list}\n")
}

/// The part of an answer that is offered at the cursor; empty for none.
pub fn shape(before: &str, answer: &str, after: &str) -> String {
    let (left, right) = line_at(before, after);
    // Marks of the model's own language, and Markdown, are not code.
    let answer = answer.split("<|").next().unwrap_or("");
    let mut out = if several_lines(before, after) {
        let lines: Vec<&str> = answer.lines().map(str::trim_end).skip_while(|l| l.is_empty()).collect();
        let n = lines.iter().position(|l| l.is_empty()).unwrap_or(lines.len()).min(LONGEST);
        lines[..n].join("\n")
    } else {
        answer.split(['\n', '\r']).next().unwrap_or("").trim_end().to_string()
    };
    if out.trim_start().starts_with("```") {
        return String::new();
    }
    // The model may write out what already stands behind the cursor.
    let right = right.trim();
    if !right.is_empty() {
        if let Some(cut) = out.strip_suffix(right) {
            out = cut.to_string();
        }
    }
    // Or the line that comes next anyway.
    let next = after.lines().skip(1).map(str::trim).find(|l| !l.is_empty());
    let first = format!("{left}{}", out.lines().next().unwrap_or(""));
    if out.trim().is_empty() || next == Some(first.trim()) && first.trim().len() > 3 {
        return String::new();
    }
    out
}

/// Whether Qu accepts the text with `insert` in it. Only what the insertion
/// brings counts, not what was wrong before. `session`: names that an earlier
/// run has left.
pub fn fits(qu: &dyn Language, before: &str, insert: &str, after: &str, path: Option<&str>, session: &[String]) -> bool {
    let open = |p: &Problem| p.message.contains("never closed");
    let syntax = |ps: &[Problem]| ps.iter().any(|p| p.kind.is_empty());
    let Some(mut now) = qu.check(&format!("{before}{insert}{after}"), path) else { return true };
    if syntax(&now) && now.iter().all(open) {
        // `for k in 0 to 9`: its `end` is still to be written.
        match qu.check(&format!("{before}{insert}\nend{after}"), path) {
            Some(closed) if !syntax(&closed) => now = closed,
            _ => return true,
        }
    }
    let (left, right) = line_at(before, after);
    let (mut first, mut from) = (before.matches('\n').count(), left.trim_end_matches(is_word).encode_utf16().count());
    if syntax(&now) {
        let without = format!("{}{}", &before[..before.len() - left.len()], &after[right.len()..]);
        match qu.check(&without, path) {
            // It was broken before: look at the finished lines alone.
            Some(ps) if syntax(&ps) => match qu.check(&format!("{left}{insert}{right}"), path) {
                Some(ps) => {
                    now = ps.into_iter().filter(|p| p.kind == "unknown-function" || p.kind == "unknown-option").collect();
                    first = 0;
                }
                None => return true,
            },
            _ => return false,
        }
    }
    let last = first + insert.matches('\n').count();
    if insert.is_empty() {
        from = usize::MAX;
    }
    !now.iter().any(|p| {
        let inside = (p.line > first || p.line == first && p.character >= from) && p.line <= last;
        inside && !session.iter().any(|n| p.message.starts_with(&format!("`{n}` ")))
    })
}

/// What Qu finds wrong with `before + new + after` that was not wrong with
/// `old` in the place of `new`, or `None` when Qu cannot be asked. The
/// problems have their place in the whole text. Without `old` everything counts.
pub fn brought(qu: &dyn Language, before: &str, new: &str, after: &str, old: Option<&str>, about: &super::prompts::About) -> Option<Vec<Problem>> {
    let path = about.path.as_deref();
    let syntax = |ps: &[Problem]| ps.iter().any(|p| p.kind.is_empty());
    let mut now = qu.check(&format!("{before}{new}{after}"), path)?;
    if let Some(old) = old {
        let was = qu.check(&format!("{before}{old}{after}"), path)?;
        if syntax(&was) && syntax(&now) {
            // The rest of the file is unfinished: look at the new piece alone,
            // which may use names of the rest.
            let first = before.matches('\n').count();
            now = qu.check(new, path)?;
            now.retain(|p| p.kind != "unknown-name");
            now.iter_mut().for_each(|p| p.line += first);
        }
        now.retain(|p| !was.iter().any(|w| w.message == p.message && w.kind == p.kind));
    }
    now.retain(|p| !about.session.iter().any(|n| p.message.starts_with(&format!("`{n}` "))));
    Some(now)
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// Knows a few functions; everything else in front of `(` is a problem.
    pub struct Small;
    impl Language for Small {
        fn check(&self, text: &str, _path: Option<&str>) -> Option<Vec<Problem>> {
            let mut out = vec![];
            let opened = text.lines().filter(|l| l.trim_start().starts_with("for ")).count();
            let closed = text.lines().filter(|l| l.trim() == "end").count();
            let p = |kind: &str, message: String, line, character| Problem { kind: kind.into(), message, line, character };
            if text.contains(",,") {
                return Some(vec![p("", "unexpected `,`".into(), 0, 0)]);
            }
            if opened > closed {
                return Some(vec![p("", "this `for` is never closed".into(), 0, 0)]);
            }
            for (n, l) in text.lines().enumerate() {
                for (i, _) in l.match_indices('(') {
                    let name = &l[l[..i].trim_end_matches(is_word).len()..i];
                    if !name.is_empty() && !self.functions().iter().any(|f| f.name == name) {
                        out.push(p("unknown-function", format!("`{name}` unknown"), n, i - name.len()));
                    }
                }
            }
            Some(out)
        }
        fn functions(&self) -> Arc<Vec<Function>> {
            let f = |n: &str, s: &str| Function { name: n.into(), signature: s.into(), summary: String::new(), common: None };
            Arc::new(vec![f("cos", "cos(x)"), f("linspace", "linspace(a, b, n)"), f("plot", "plot(x, y, [label=])"), f("sin", "sin(x)")])
        }
    }

    #[test]
    fn functions_that_begin_like_the_word_and_those_in_use() {
        let all = Small.functions();
        assert_eq!(functions_near("x = sin(2)\ny = li", &all), "# Functions of Qu:\n# linspace(a, b, n)\n# sin(x)\n\n");
        assert_eq!(functions_near("a = 1\n", &all), "");
    }

    #[test]
    fn the_rest_of_a_line_or_a_few_lines() {
        assert_eq!(shape("y = si", "n(x)\nplot(x, y)", "\n"), "n(x)");
        assert_eq!(shape("# a sine\n", "x = 1\ny = sin(x)\n\nplot(x, y)", ""), "x = 1\ny = sin(x)");
        assert_eq!(shape("", &"a = 1\n".repeat(40), "").lines().count(), LONGEST);
        // Nothing is offered for a finished line, a fence or the model's own marks.
        assert_eq!(shape("y = 1", "\nz = 2", "\n"), "");
        assert_eq!(shape("", "```qu\nx = 1\n```", ""), "");
        assert_eq!(shape("y = ", "3<|endoftext|>", ""), "3");
    }

    #[test]
    fn what_stands_there_already_is_not_repeated() {
        assert_eq!(shape("plot(x, ", "y)", ")\nz = 1"), "y");
        assert_eq!(shape("a = 1\n", "plot(x, y)", "\nplot(x, y)\n"), "");
        assert_eq!(shape("plo", "t(x, y)", "\nplot(x, y)\n"), "");
    }

    #[test]
    fn only_what_qu_knows_is_offered() {
        let ok = |b: &str, i: &str, a: &str| fits(&Small, b, i, a, None, &[]);
        assert!(ok("y = ", "sin(x)", "\n"));
        assert!(!ok("y = ", "arange(3)", "\n"));
        assert!(!ok("y = ara", "nge(3)", "\n"), "the word that is being typed counts");
        assert!(ok("y = mine(2)\nz = ", "sin(y)", "\nq = other(1)"), "what was wrong before does not count");
        assert!(ok("y = mine(2) + ", "sin(y)", "\n"), "nor earlier in the line");
        assert!(!ok("y = ", "sin(1,,2)", "\n"));
        assert!(fits(&Small, "y = ", "mine(2)", "", None, &["mine".into()]), "known from an earlier run");
    }

    #[test]
    fn what_an_answer_brings_with_it() {
        let about = |session: &[&str]| crate::ai::prompts::About { session: session.iter().map(|s| s.to_string()).collect(), ..Default::default() };
        let lines = |b: &str, n: &str, a: &str, old| brought(&Small, b, n, a, old, &about(&[])).unwrap().iter().map(|p| p.line).collect::<Vec<_>>();
        assert_eq!(lines("x = 1\n", "y = sin(x)\nz = arange(3)", "\n", Some("")), [2]);
        assert_eq!(lines("x = mine(1)\n", "y = sin(x)", "\n", Some("")), [0usize; 0], "wrong before, not brought");
        assert_eq!(lines("", "y = mine(x)", "", None), [0], "in a corrected script everything counts");
        assert_eq!(lines("", "for k in 0 to 9\ny = sin(k)", "", Some("")).len(), 1, "an answer is complete");
        assert_eq!(lines("a = f(1,,2)\n", "y = sin(x)", "\n", Some("")), [0usize; 0]);
        assert_eq!(lines("a = f(1,,2)\n", "y = arange(x)", "\n", Some("")), [1]);
        assert!(brought(&Small, "", "y = mine(2)", "", None, &about(&["mine"])).unwrap().is_empty());
    }

    #[test]
    fn an_open_block_is_fine_and_a_broken_script_still_gets_help() {
        let ok = |b: &str, i: &str, a: &str| fits(&Small, b, i, a, None, &[]);
        assert!(ok("for k in ", "0 to 9", "\n"));
        assert!(!ok("for k in ", "range(9)", "\n"));
        assert!(ok("a = f(1,,2)\ny = ", "sin(x)", "\n"));
        assert!(!ok("a = f(1,,2)\ny = ", "arange(3)", "\n"));
    }
}
