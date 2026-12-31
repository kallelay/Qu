//! A review of a script: what Qu itself finds, then what the model says, as far
//! as it can be true. A model quotes the lines it means. A finding whose lines
//! are not in the file is dropped, so is one that says a name does not exist
//! when Qu knows it. A change that Qu would reject is not offered.

use super::prompts::{self, About};
use super::typing::{self, Language, Problem};
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Finding {
    /// Lines of the file, counted from 1.
    pub from: usize,
    pub to: usize,
    /// These lines as they are now: the page finds them again after other changes.
    pub code: String,
    /// `error`, `warning` or `hint`.
    pub severity: &'static str,
    pub why: String,
    /// Found by Qu and not by the model: it is certain.
    pub certain: bool,
    /// The new text of the lines.
    pub fix: Option<String>,
    pub note: Option<String>,
}

#[derive(Debug, Default, PartialEq, Serialize)]
pub struct Review {
    pub findings: Vec<Finding>,
    /// Findings of the model that cannot be true.
    pub dropped: usize,
}

/// How the model is asked to answer; `own`: what Qu has found by itself.
pub fn form(own: &[Problem]) -> String {
    let mut out = FORM.to_string();
    if own.iter().all(|p| !p.kind.is_empty()) {
        out += "\n\nQu has read this file: its syntax is right";
        out += if own.is_empty() { ", and every name and function in it exists." } else { "." };
        out += " Look at what it computes.";
    }
    if !own.is_empty() {
        out += "\n\nQu itself has found these mistakes. Begin with one <finding> for each of them, with a <fix>:\n";
        out.extend(own.iter().map(|p| format!("- line {}: {}\n", p.line + 1, p.message)));
    }
    out.trim_end().to_string()
}

const FORM: &str = "Each line of the file has its number in front, for example `12| x = 1`. The number is not part of the file. \
Answer only with findings in this form, the most important first, at most 12:

<finding line=\"12\" severity=\"error\">
<code>
the line or lines this is about, copied exactly, without the numbers
</code>
<why>
What goes wrong and when, in one or two sentences.
</why>
<fix>
the new text for exactly the lines in <code>
</fix>
</finding>

severity is \"error\" when the script stops or gives a wrong result, \"warning\" when that happens for some inputs, \"hint\" when it works but could be simpler or faster. \
Leave out <fix> when there is no clear correction. Report only what the code shows: no matters of taste, no praise, no summary. Decide before you write: a finding states a mistake and does not weigh whether there is one. \
If you find nothing, answer with <nothing/>.";

/// What stands between two marks, without the line ends beside them.
fn between<'a>(text: &'a str, tag: &str) -> Option<&'a str> {
    let from = text.find(&format!("<{tag}>"))? + tag.len() + 2;
    let to = from + text[from..].rfind(&format!("</{tag}>"))?;
    Some(text[from..to].trim_matches(['\n', '\r']))
}

/// The lines of a quoted piece, without a fence and without copied numbers.
fn bare(piece: &str) -> Vec<String> {
    let text = if piece.trim_start().starts_with("```") { prompts::code_of(piece) } else { piece.to_string() };
    let mut lines: Vec<&str> = text.lines().map(str::trim_end).collect();
    while lines.last().is_some_and(|l| l.is_empty()) {
        lines.pop();
    }
    let blank = lines.iter().take_while(|l| l.is_empty()).count();
    lines.drain(..blank);
    let number = |l: &&str| l.split_once('|').filter(|(n, _)| n.trim().parse::<usize>().is_ok()).map(|(_, t)| t.strip_prefix(' ').unwrap_or(t).to_string());
    lines.iter().map(number).collect::<Option<Vec<_>>>().unwrap_or_else(|| lines.iter().map(|l| l.to_string()).collect())
}

/// Where `quoted` stands in the file, counted from 0; the place nearest to `line`.
fn place(file: &[&str], quoted: &[String], line: usize) -> Option<usize> {
    let same = |at: usize| quoted.iter().enumerate().all(|(i, q)| file[at + i].trim() == q.trim());
    if quoted.is_empty() || quoted.len() > file.len() {
        return None;
    }
    (0..=file.len() - quoted.len()).filter(|at| same(*at)).min_by_key(|at| (at + 1).abs_diff(line))
}

/// `fix` as deep as the lines it replaces.
fn as_deep(old: &str, fix: Vec<String>) -> String {
    let depth = |l: &str| l[..l.len() - l.trim_start().len()].to_string();
    let (was, is) = (depth(old), fix.first().map(|l| depth(l)).unwrap_or_default());
    let more = was.strip_prefix(is.as_str()).unwrap_or("");
    fix.iter().map(|l| if l.is_empty() { l.clone() } else { format!("{more}{l}") }).collect::<Vec<_>>().join("\n")
}

/// "`rms` does not exist", "syntax error": Qu knows that better. True when the
/// finding, for line `at` (from 0), says so although it is not: of a function
/// that Qu or the file has, and of a variable that a line above has set. Whether
/// a variable is set in every case, only running shows, so that stays.
fn refuted(why: &str, own: &[Problem], qu: &dyn Language, lines: &[&str], at: usize) -> bool {
    let low = why.to_lowercase();
    let syntax = ["syntax error", "invalid syntax", "is not valid qu", "missing `end`", "will not parse"];
    if own.iter().all(|p| !p.kind.is_empty()) && syntax.iter().any(|s| low.contains(s)) {
        return true;
    }
    let gone = ["not defined", "does not exist", "doesn't exist", "isn't defined", "not a function", "unknown function", "not a known", "not a built-in", "not a builtin", "never defined", "not imported", "undefined variable", "undefined function"];
    // "The column `mean` does not exist": that is not about the function.
    let other = ["column", "field", "option", "argument", "key", "file", "row", "element", "index", "member", "property"];
    let functions = qu.functions();
    let is_there = |name: &str| {
        let sets = |l: &str| l.strip_prefix(name).map(str::trim_start).is_some_and(|r| r.starts_with('=') && !r.starts_with("=="));
        let defines = |l: &str| {
            let l = l.trim_start();
            let l = l.strip_prefix("function ").map(str::trim_start).unwrap_or_else(|| if l.contains(":=") { l } else { "" });
            l.strip_prefix(name).is_some_and(|r| r.trim_start().starts_with('('))
        };
        functions.iter().any(|f| f.name == name) || lines.iter().any(|l| defines(l)) || lines[..at.min(lines.len())].iter().any(|l| sets(l))
    };
    let parts: Vec<&str> = why.split('`').collect();
    // The names stand in every second part.
    (1..parts.len()).step_by(2).any(|i| {
        let name = parts[i].split(['(', ' ']).next().unwrap_or("");
        let is_name = name.starts_with(|c: char| c.is_alphabetic() || c == '_') && name.chars().all(|c| c.is_alphanumeric() || matches!(c, '_' | '.'));
        let sentence = |t: &str| t.split(['.', ';']).next().unwrap_or("").to_lowercase();
        let after = parts.get(i + 1).map(|t| sentence(t)).unwrap_or_default();
        let before = parts[i - 1].rsplit(['.', ';']).next().unwrap_or("").to_lowercase();
        let says = gone.iter().any(|g| after.contains(g)) || ["unknown function ", "undefined function ", "undefined variable "].iter().any(|g| before.ends_with(g));
        is_name && says && !other.iter().any(|o| before.contains(o) || after.contains(o)) && is_there(name)
    })
}

/// The model talks itself out of the finding, or ends it with the words that all
/// is well. "This is fine for positive values, but ..." is a finding.
fn withdrawn(why: &str) -> bool {
    let low = why.to_lowercase();
    if low.starts_with("wait,") || [". wait,", "but wait", "let me re"].iter().any(|s| low.contains(s)) {
        return true;
    }
    let last = low.split_inclusive(['.', '!', ';']).rfind(|s| s.len() > 2).unwrap_or("");
    let well = ["no error here", "not an error", "no mistake here", "not a mistake", "is actually correct", "is actually fine", "this is correct", "correctly calculates", "correctly computes", "this is fine", "seems intentional", "no change is needed", "no change needed"];
    well.iter().any(|s| last.contains(s)) && !["but ", "however", "except", "unless", "only ", "although", "gives", "which "].iter().any(|s| last.contains(s))
}

/// The review in an answer; `None` when the answer is not in the form asked for.
pub fn read(qu: &dyn Language, file: &str, own: &[Problem], answer: &str, about: &About) -> Option<Review> {
    let lines: Vec<&str> = file.lines().collect();
    let text_of = |from: usize, n: usize| lines[from..from + n].join("\n");
    let mut review = Review::default();
    let mut rest = answer;
    let mut any = false;
    let mut said: Vec<Finding> = vec![];
    while let Some(i) = rest.find("<finding") {
        let one = &rest[i..];
        // One that breaks off (the answer was too long) is left out.
        let Some(end) = one.find("</finding>") else { any = true; break };
        any = true;
        rest = &one[end + 10..];
        let one = &one[..end];
        let head = &one[..one.find('>').unwrap_or(0)];
        let line = head.split("line").nth(1).unwrap_or("").split(|c: char| !c.is_ascii_digit()).find_map(|n| n.parse().ok()).unwrap_or(1);
        let severity = ["error", "warning"].into_iter().find(|s| head.contains(s)).unwrap_or("hint");
        let why = between(one, "why").unwrap_or("").trim().to_string();
        let quoted = bare(between(one, "code").unwrap_or(""));
        let found = place(&lines, &quoted, line).filter(|at| !why.is_empty() && !refuted(&why, own, qu, &lines, *at) && !withdrawn(&why));
        let Some(at) = found else { review.dropped += 1; continue };
        let code = text_of(at, quoted.len());
        let mut f = Finding { from: at + 1, to: at + quoted.len(), code: code.clone(), severity, why, certain: false, fix: None, note: None };
        if said.iter().any(|o| o.from == f.from && o.to == f.to && o.why == f.why) {
            continue;
        }
        if let Some(fix) = between(one, "fix") {
            let fix = as_deep(&code, bare(fix));
            let join = |a: usize, b: usize| lines[a..b].iter().map(|l| format!("{l}\n")).collect::<String>();
            let (before, after) = (join(0, at), format!("\n{}", join(at + quoted.len(), lines.len())));
            let wrong = typing::brought(qu, &before, &fix, &after, Some(&code), about).unwrap_or_default();
            if let Some(p) = wrong.first() {
                f.note = Some(format!("The change that came with it is left out, because Qu finds a mistake in it: {}", p.message));
            } else if fix != code {
                f.fix = Some(fix);
            }
        }
        said.push(f);
    }
    if !any && !answer.contains("<nothing") {
        return None;
    }
    // Qu's own findings, each with the change of the model that ends it.
    for p in own {
        let n = p.line + 1;
        let ends = |f: &Finding| {
            let Some(fix) = f.fix.as_ref().filter(|_| f.from <= n && n <= f.to) else { return false };
            let whole = [&lines[..f.from - 1], &[fix.as_str()], &lines[f.to..]].concat().join("\n");
            qu.check(&whole, about.path.as_deref()).is_some_and(|now| !now.iter().any(|q| q.kind == p.kind && q.message == p.message))
        };
        let by_model = said.iter().position(ends).map(|i| said.remove(i));
        let (from, to, fix) = by_model.map_or((n, n, None), |f| (f.from, f.to, f.fix));
        let code = if n <= lines.len() { text_of(from - 1, to + 1 - from) } else { String::new() };
        review.findings.push(Finding { from, to, code, severity: "error", why: p.message.clone(), certain: true, fix, note: None });
    }
    review.findings.append(&mut said);
    review.findings.sort_by_key(|f| (f.from, !f.certain));
    Some(review)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    /// Knows `rms` and `mean`; `rmss` is a mistake, and so is an open bracket.
    struct Small;
    impl Language for Small {
        fn functions(&self) -> Arc<Vec<typing::Function>> {
            Arc::new(["rms", "mean"].map(|n| typing::Function { name: n.into(), signature: format!("{n}(x)"), summary: String::new(), common: None }).into())
        }
        fn check(&self, text: &str, _: Option<&str>) -> Option<Vec<Problem>> {
            Some(text.lines().enumerate().flat_map(|(line, l)| {
                let p = |kind: &str, message: &str| Problem { kind: kind.into(), message: message.into(), line, character: 0 };
                let mut out = vec![];
                if l.contains("rmss(") { out.push(p("unknown-function", "unknown function `rmss` -- did you mean rms?")); }
                if l.matches('(').count() != l.matches(')').count() { out.push(p("", "expected `)`")); }
                out
            }).collect())
        }
    }
    const FILE: &str = "x = [1, 2, 3]\nfor k in 1 to 3\n    y = x[k]\nend\nz = rmss(x)\ny = x[k]\n";
    fn review(answer: &str) -> Review {
        let own = Small.check(FILE, None).unwrap();
        read(&Small, FILE, &own, answer, &About::default()).unwrap()
    }
    fn one(line: usize, code: &str, why: &str, fix: &str) -> String {
        let fix = if fix.is_empty() { String::new() } else { format!("<fix>\n{fix}\n</fix>\n") };
        format!("<finding line=\"{line}\" severity=\"error\">\n<code>\n{code}\n</code>\n<why>\n{why}\n</why>\n{fix}</finding>\n")
    }

    #[test]
    fn a_finding_has_the_place_of_the_lines_it_quotes() {
        let r = review(&one(2, "for k in 1 to 3", "`x` has 3 values, counted from 0, so `x[3]` is out of range.", "for k in 0 to 2"));
        let f = &r.findings[0];
        assert_eq!((f.from, f.to, f.severity, f.fix.as_deref(), f.certain), (2, 2, "error", Some("for k in 0 to 2"), false));
        // a wrong number, copied numbers, a fence: the quoted text decides
        for code in ["for k in 1 to 3", "2| for k in 1 to 3", "```qu\nfor k in 1 to 3\n```"] {
            assert_eq!(review(&one(4, code, "x", "")).findings[0].from, 2, "{code}");
        }
        // twice in the file: the one nearer to the number
        assert_eq!(review(&one(3, "y = x[k]", "a", "")).findings[0].from, 3);
        assert_eq!(review(&one(6, "y = x[k]", "a", "")).findings[1].from, 6);
        // the change is as deep as the line it replaces
        let deep = review(&one(3, "y = x[k]", "a", "y = x[k]\ny = 2 * y"));
        assert_eq!(deep.findings[0].fix.as_deref(), Some("    y = x[k]\n    y = 2 * y"));
    }

    #[test]
    fn what_cannot_be_true_is_dropped() {
        for (code, why) in [
            ("w = 5", "`w` is never used."),
            ("", "Something is wrong."),
            ("x = [1, 2, 3]", ""),
            ("for k in 1 to 3", "The function `mean` is not defined in Qu."),
            ("for k in 1 to 3", "`x` does not exist here."),
            ("for k in 1 to 3", "This is a syntax error: a colon is missing."),
            ("for k in 1 to 3", "This could be out of range. But wait, 3 is the last one."),
            ("x = [1, 2, 3]", "This correctly calculates the vector."),
        ] {
            let r = review(&one(2, code, why, ""));
            assert_eq!((r.findings.len(), r.dropped), (1, 1), "only Qu's own is left: {code} {why}");
        }
        // what only sounds like it stays
        for why in [
            "The logarithm of 0 is not defined, and `x` can be 0.",
            "The file does not exist on another PC.",
            "`z` is not defined when the file has 3 values or fewer, so the script stops here.",
            "`k` is used before it is defined: it is not defined until line 2.",
            "The column `mean` does not exist in `x`.",
            "This is fine for positive values, but a 0 in `x` gives -inf.",
            "Dividing by 0 is not an error in Qu but gives inf, which then spoils the mean.",
            "Dividing by 0 is not an error in Qu. The inf then spoils the mean.",
        ] {
            assert_eq!(review(&one(1, "x = [1, 2, 3]", why, "")).dropped, 0, "{why}");
        }
    }

    #[test]
    fn a_change_that_qu_rejects_is_not_offered() {
        let r = review(&one(1, "x = [1, 2, 3]", "a", "x = rmss([1, 2, 3]"));
        assert_eq!(r.findings[0].fix, None);
        assert!(r.findings[0].note.as_ref().unwrap().contains("Qu finds a mistake"));
        assert_eq!(review(&one(1, "x = [1, 2, 3]", "a", "x = [1, 2, 3]")).findings[0].fix, None, "no change at all");
    }

    #[test]
    fn a_mistake_that_qu_finds_is_there_with_or_without_the_model() {
        let alone = review("<nothing/>");
        assert_eq!((alone.findings.len(), alone.findings[0].from, alone.findings[0].certain, &alone.findings[0].fix), (1, 5, true, &None));
        let with = review(&one(5, "z = rmss(x)", "The function `rmss` does not exist.", "z = rms(x)"));
        assert_eq!((with.findings.len(), with.dropped), (1, 0));
        assert_eq!((with.findings[0].certain, with.findings[0].fix.as_deref()), (true, Some("z = rms(x)")));
        assert!(with.findings[0].why.contains("did you mean rms"));
    }

    #[test]
    fn an_answer_in_another_form_is_no_review() {
        let own = Small.check(FILE, None).unwrap();
        assert_eq!(read(&Small, FILE, &own, "The code looks good to me!", &About::default()), None);
        assert_eq!(read(&Small, FILE, &own, "", &About::default()), None);
        // the end was cut off: what is complete counts
        let cut = one(2, "for k in 1 to 3", "a", "") + "<finding line=\"3\" severity=\"hint\">\n<code>\n    y";
        assert_eq!(review(&cut).findings.len(), 2);
        assert!(form(&own).contains("- line 5: unknown function `rmss`") && !form(&[]).contains("Qu itself"));
    }
}
