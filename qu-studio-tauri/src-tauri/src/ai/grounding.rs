//! Which functions of Qu belong to a request.
//!
//! A model knows Python and MATLAB far better than Qu and invents functions
//! that sound right. It is told the call forms of those that share words with
//! the request, of those the file uses, and of the ones people use most.

use super::typing::Function;
use std::collections::{HashMap, HashSet};

const CLOSEST: usize = 25;
const IN_USE: usize = 15;
const COMMON: usize = 90;

/// Words that say nothing about the function that is wanted.
const EMPTY: &[&str] = &[
    "a", "an", "the", "of", "to", "in", "on", "with", "and", "or", "for", "is", "it", "this", "that", "into", "from", "by", "as", "at", "be",
    "are", "not", "all", "each", "its", "my", "me", "new", "use", "using", "put", "make", "code", "write", "function", "variable", "result",
    "value", "values", "number", "numbers", "one", "two", "up", "where", "which", "return", "returns", "their", "than", "then", "without",
    "name", "first", "second", "last", "same", "out",
];

fn stem(w: &str) -> String {
    if w.len() > 4 {
        for end in ["ations", "ation", "ing", "ers", "er", "ed", "es", "s", "ly"] {
            if let Some(s) = w.strip_suffix(end) {
                return s.to_string();
            }
        }
        return w.to_string();
    }
    w.strip_suffix('s').unwrap_or(w).to_string()
}

fn words(text: &str) -> HashSet<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .map(|w| w.trim_start_matches(|c: char| c.is_ascii_digit()))
        .filter(|w| w.len() > 1 && !EMPTY.contains(w))
        .map(stem)
        .collect()
}

/// The functions whose names and descriptions share the rarest words with `ask`.
fn closest<'a>(ask: &str, all: &'a [Function]) -> Vec<&'a Function> {
    let known: Vec<(HashSet<String>, HashSet<String>)> = all.iter().map(|f| (words(&f.name), words(&f.summary))).collect();
    let mut seen: HashMap<&str, usize> = HashMap::new();
    for (name, summary) in &known {
        for w in name.union(summary) {
            *seen.entry(w).or_default() += 1;
        }
    }
    let asked = words(ask);
    let mut scored: Vec<(f64, &Function)> = vec![];
    for (f, (name, summary)) in all.iter().zip(&known) {
        let mut score = 0.0;
        for w in &asked {
            let rare = seen.get(w.as_str()).map_or(0.0, |n| (all.len() as f64 / *n as f64).ln());
            let alike = |n: &String| w.len() > 3 && n.len() > 3 && (n.starts_with(w.as_str()) || w.starts_with(n.as_str()));
            if name.contains(w) {
                score += 3.0 * rare;
            } else if name.iter().any(alike) {
                score += 2.0 * rare;
            }
            if summary.contains(w) {
                score += rare;
            }
        }
        if score > 0.0 {
            scored.push((score, f));
        }
    }
    scored.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.name.cmp(&b.1.name)));
    scored.into_iter().take(CLOSEST).map(|(_, f)| f).collect()
}

/// The part of the instructions that names functions; empty when Qu could not
/// be asked for them.
pub fn functions_for(ask: &str, file: &str, all: &[Function]) -> String {
    if all.is_empty() {
        return String::new();
    }
    // The end of the text stands nearest to where the work is.
    let mut listed: Vec<&Function> = vec![];
    for w in file.rsplit(|c: char| !(c.is_alphanumeric() || c == '_')).filter(|w| w.len() > 1) {
        if listed.len() == IN_USE {
            break;
        }
        if let Some(f) = all.iter().find(|f| f.name == w).filter(|_| !listed.iter().any(|l| l.name == w)) {
            listed.push(f);
        }
    }
    for f in closest(ask, all) {
        if !listed.iter().any(|l| l.name == f.name) {
            listed.push(f);
        }
    }
    let mut common: Vec<&Function> = all.iter().filter(|f| f.common.is_some() && !listed.iter().any(|l| l.name == f.name)).collect();
    common.sort_by_key(|f| f.common);
    let mut out = String::from("Functions of Qu. Use only functions that exist; when none fits, write the calculation yourself.\n");
    for f in &listed {
        out += &format!("{} -- {}\n", f.signature, short(&f.summary));
    }
    if !common.is_empty() {
        out += "Other common functions:\n";
        for f in common.iter().take(COMMON) {
            out += &f.signature;
            out.push('\n');
        }
    }
    out.push('\n');
    out
}

fn short(summary: &str) -> String {
    match summary.char_indices().nth(107) {
        Some((i, _)) if summary[i..].chars().count() > 3 => format!("{}...", &summary[..i]),
        _ => summary.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all() -> Vec<Function> {
        let f = |name: &str, signature: &str, summary: &str, common| Function { name: name.into(), signature: signature.into(), summary: summary.into(), common };
        vec![
            f("butter", "butter(order, kind, cutoff, fs)", "Butterworth filter", Some(3)),
            f("filtfilt", "filtfilt(f, x)", "Filters a signal forwards and backwards, without delay", None),
            f("kmeans", "kmeans(X, k)", "Groups the rows of a matrix into k clusters", None),
            f("plot", "plot(x, y)", "Draws a line", Some(1)),
            f("print", "print(x)", "Writes a value", Some(0)),
            f("svd", "svd(A)", "Singular value decomposition", None),
        ]
    }

    #[test]
    fn what_shares_words_with_the_request_comes_with_its_description() {
        let t = functions_for("Filter the signal x with a low pass", "s = svd(A)", &all());
        assert!(t.contains("filtfilt(f, x) -- Filters a signal") && t.contains("butter(order, kind, cutoff, fs) -- Butterworth"), "{t}");
        assert!(t.contains("svd(A) -- "), "what the file uses is named, too: {t}");
        assert!(!t.contains("kmeans"), "{t}");
        let common = t.split("Other common functions:\n").nth(1).unwrap();
        assert_eq!(common.trim(), "print(x)\nplot(x, y)", "the most used first, none twice");
        assert_eq!(functions_for("filter", "", &[]), "");
    }

    #[test]
    fn long_descriptions_are_cut() {
        assert_eq!(short("ä".repeat(110).as_str()), "ä".repeat(110));
        assert_eq!(short("ä".repeat(111).as_str()), format!("{}...", "ä".repeat(107)));
    }
}
