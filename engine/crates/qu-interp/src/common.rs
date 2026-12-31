//! Which functions people use most: the order of suggestions in an editor, and
//! what a language model is told about first.
//!
//! `common_names.txt` counts in how many of Qu's own programs (catalogue,
//! examples, every code block of the handbook) a function is called, most
//! frequent first. `QU_UPDATE_COMMON=1` with the test below writes it anew.

use std::collections::HashMap;
use std::sync::OnceLock;

const NAMES: &str = include_str!("common_names.txt");

/// 0 for the most used function; `None` for one that is rarely needed.
pub fn rank(name: &str) -> Option<usize> {
    static RANK: OnceLock<HashMap<&'static str, usize>> = OnceLock::new();
    RANK.get_or_init(|| NAMES.lines().map(str::trim).filter(|l| !l.is_empty()).zip(0..).collect()).get(name).copied()
}

#[cfg(test)]
mod tests {
    use super::*;
    use qu_lexer::Tok;
    use std::collections::HashSet;
    use std::path::Path;

    /// The programs in a folder, each code block of a page as one.
    fn programs(dir: &Path, out: &mut Vec<String>) {
        let mut entries: Vec<_> = std::fs::read_dir(dir).unwrap().flatten().map(|e| e.path()).collect();
        entries.sort();
        for p in entries {
            if p.is_dir() {
                programs(&p, out);
            } else if p.extension().is_some_and(|e| e == "qu") {
                out.push(std::fs::read_to_string(&p).unwrap());
            } else if p.extension().is_some_and(|e| e == "md") {
                let text = std::fs::read_to_string(&p).unwrap();
                let mut block: Option<String> = None;
                for l in text.lines() {
                    match &mut block {
                        None if l.starts_with("```qu") => block = Some(String::new()),
                        None => {}
                        Some(_) if l.starts_with("```") => out.extend(block.take()),
                        Some(b) => {
                            b.push_str(l);
                            b.push('\n');
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn the_common_functions_exist() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
        if std::env::var_os("QU_UPDATE_COMMON").is_some() {
            let mut all = vec![];
            for dir in ["catalog", "engine/examples", "book/src"] {
                programs(&root.join(dir), &mut all);
            }
            let mut count: HashMap<&str, usize> = HashMap::new();
            for src in &all {
                let toks = qu_lexer::lex(src);
                let mut used: HashSet<&str> = HashSet::new();
                for (i, w) in toks.windows(2).enumerate() {
                    let member = i > 0 && matches!(toks[i - 1].tok, Tok::Op(".") | Tok::Keyword("function"));
                    if let (Tok::Ident(n), Tok::Op("("), false) = (&w[0].tok, &w[1].tok, member) {
                        used.extend(crate::BUILTIN_NAMES.iter().find(|b| *b == n));
                    }
                }
                for n in used {
                    *count.entry(n).or_default() += 1;
                }
            }
            let mut list: Vec<(&str, usize)> = count.into_iter().filter(|c| c.1 >= 4).collect();
            list.sort_by_key(|(n, c)| (std::cmp::Reverse(*c), *n));
            let text: String = list.iter().take(300).map(|(n, _)| format!("{n}\n")).collect();
            std::fs::write(root.join("engine/crates/qu-interp/src/common_names.txt"), text).unwrap();
            return;
        }
        let names: Vec<&str> = NAMES.lines().collect();
        assert!(names.len() > 100);
        for n in &names {
            assert!(crate::BUILTIN_NAMES.contains(n), "{n}");
        }
        assert!(rank("sin").unwrap() < 40);
        assert_eq!(rank("sigma_delta"), None);
    }
}
