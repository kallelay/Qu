//! The prompt in a terminal: the answer of a sum stands beside it while it is
//! typed, Tab completes names, the arrow keys bring back earlier lines, and an
//! open call shows its arguments.
//!
//! Only for a person at a keyboard. Lines from a pipe or a file are read
//! plainly in `cmd_repl`.

use qu_interp::Interp;
use rustyline::completion::{Completer, Pair};
use rustyline::error::ReadlineError;
use rustyline::highlight::Highlighter;
use rustyline::hint::{Hint, Hinter};
use rustyline::history::FileHistory;
use rustyline::validate::Validator;
use rustyline::{ColorMode, CompletionType, Config, Context, Editor, Helper};
use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};

pub enum Line {
    Text(String),
    /// Ctrl+C: away with what was typed.
    Dropped,
    End,
}

pub struct Prompt {
    editor: Editor<Help, FileHistory>,
    history: Option<PathBuf>,
}

struct Help {
    session: Rc<RefCell<Interp>>,
    /// Inside an unfinished block a line has no answer of its own.
    first: Cell<bool>,
}

/// Shown behind the line, never part of it.
struct Beside(String);

impl Hint for Beside {
    fn display(&self) -> &str {
        &self.0
    }
    fn completion(&self) -> Option<&str> {
        None
    }
}

impl Prompt {
    /// `None` when nobody sits at a terminal.
    pub fn new(session: Rc<RefCell<Interp>>) -> Option<Prompt> {
        use std::io::IsTerminal;
        if !std::io::stdin().is_terminal() || !std::io::stdout().is_terminal() {
            return None;
        }
        // `NO_COLOR` (no-color.org): any value turns the colours off.
        let colour = if std::env::var_os("NO_COLOR").is_some_and(|v| !v.is_empty()) { ColorMode::Disabled } else { ColorMode::Enabled };
        let config = Config::builder()
            .completion_type(CompletionType::List)
            .history_ignore_space(true)
            .color_mode(colour)
            .max_history_size(2000)
            .ok()?
            .build();
        let mut editor = Editor::with_config(config).ok()?;
        editor.set_helper(Some(Help { session, first: Cell::new(true) }));
        let history = history_file();
        if let Some(h) = &history {
            let _ = editor.load_history(h);
        }
        Some(Prompt { editor, history })
    }

    pub fn read(&mut self, first: bool) -> Result<Line, String> {
        if let Some(h) = self.editor.helper() {
            h.first.set(first);
        }
        match self.editor.readline(if first { "qu> " } else { "...> " }) {
            Ok(line) => Ok(Line::Text(line)),
            Err(ReadlineError::Interrupted) => Ok(Line::Dropped),
            Err(ReadlineError::Eof) => Ok(Line::End),
            Err(e) => Err(e.to_string()),
        }
    }
}

impl Prompt {
    /// Keeps a finished input for the up arrow: a block as one piece, with its
    /// indented lines.
    pub fn remember(&mut self, src: &str) {
        // Up brings back work, not `:quit`.
        if src.trim().is_empty() || src.trim_start().starts_with(':') || matches!(src.trim(), "quit" | "exit" | "help" | "?") {
            return;
        }
        if self.editor.add_history_entry(src).unwrap_or(false) {
            if let Some(h) = &self.history {
                let _ = self.editor.append_history(h);
            }
        }
    }
}

/// Ctrl+C while a line runs stops the line and keeps the session: it sets
/// `stop`, which the interpreter looks at before each statement. A second
/// Ctrl+C, for something that does not get that far, ends Qu as before.
pub fn ctrl_c_stops(stop: Arc<AtomicBool>) {
    static STOP: OnceLock<Arc<AtomicBool>> = OnceLock::new();
    /// Whether this press was taken.
    fn pressed() -> bool {
        STOP.get().is_some_and(|s| !s.swap(true, Ordering::SeqCst))
    }
    if STOP.set(stop).is_err() {
        return;
    }
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        extern "system" {
            fn SetConsoleCtrlHandler(handler: Option<unsafe extern "system" fn(u32) -> i32>, add: i32) -> i32;
        }
        unsafe extern "system" fn handler(kind: u32) -> i32 {
            // 0 is Ctrl+C; closing the window and the rest go their way.
            (kind == 0 && pressed()) as i32
        }
        // SAFETY: the handler has the signature asked for and lives for ever.
        unsafe {
            SetConsoleCtrlHandler(Some(handler), 1);
        }
    }
    #[cfg(unix)]
    {
        extern "C" {
            fn signal(signum: i32, handler: usize) -> usize;
            fn _exit(status: i32) -> !;
        }
        extern "C" fn handler(_: i32) {
            if !pressed() {
                // SAFETY: allowed in a signal handler.
                unsafe { _exit(130) }
            }
        }
        // SAFETY: 2 is SIGINT; the handler only touches atomics or leaves.
        unsafe {
            signal(2, handler as extern "C" fn(i32) as usize);
        }
    }
}

/// `QU_HISTORY` names another file; `QU_HISTORY=0` keeps nothing.
fn history_file() -> Option<PathBuf> {
    if let Some(h) = std::env::var_os("QU_HISTORY") {
        return (h != "0" && !h.is_empty()).then(|| h.into());
    }
    let dir = qu_interp::app_window::data_folder();
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir.join("history.txt"))
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The function whose brackets are still open at the end of the line.
fn open_call(line: &str) -> Option<&str> {
    let mut open: Vec<usize> = vec![];
    for t in qu_lexer::lex(line) {
        match t.tok {
            qu_lexer::Tok::Op("(") => open.push(t.span.start),
            qu_lexer::Tok::Op(")") => {
                open.pop();
            }
            _ => {}
        }
    }
    let before = &line[..*open.last()?];
    let name = &before[before.trim_end_matches(is_word).len()..];
    (!name.is_empty()).then_some(name)
}

impl Hinter for Help {
    type Hint = Beside;

    fn hint(&self, line: &str, pos: usize, _: &Context<'_>) -> Option<Beside> {
        if pos < line.len() || line.trim().is_empty() {
            return None;
        }
        if self.first.get() {
            if let Some(q) = self.session.try_borrow_mut().ok()?.quick_value(line) {
                return (!q.text.contains('\n')).then(|| Beside(format!("  = {}", q.text)));
            }
        }
        let form = qu_interp::builtin_docs::builtin_doc(open_call(line)?)?.signature;
        let short: String = form.chars().take(70).collect();
        Some(Beside(format!("   {short}{}", if short.len() < form.len() { "..." } else { "" })))
    }
}

impl Completer for Help {
    type Candidate = Pair;

    fn complete(&self, line: &str, pos: usize, _: &Context<'_>) -> rustyline::Result<(usize, Vec<Pair>)> {
        let start = line[..pos].trim_end_matches(is_word).len();
        let begun = &line[start..pos];
        if begun.is_empty() {
            return Ok((pos, vec![]));
        }
        let pair = |name: &str| Pair { display: name.to_string(), replacement: name.to_string() };
        let mut own: Vec<String> = match self.session.try_borrow() {
            Ok(it) => it.global_bindings().map(|(n, _)| n.to_string()).filter(|n| n.starts_with(begun)).collect(),
            Err(_) => vec![],
        };
        own.sort();
        let mut known: Vec<&str> = qu_interp::builtin_docs::BUILTIN_DOCS
            .iter()
            .map(|d| d.name)
            .filter(|n| n.starts_with(begun) && !n.contains('.') && !own.iter().any(|o| o == n))
            .collect();
        known.sort_by_key(|n| (qu_interp::common::rank(n).unwrap_or(usize::MAX), *n));
        Ok((start, own.iter().map(|n| pair(n)).chain(known.into_iter().map(pair)).collect()))
    }
}

impl Highlighter for Help {
    fn highlight_prompt<'b, 's: 'b, 'p: 'b>(&'s self, prompt: &'p str, _: bool) -> Cow<'b, str> {
        Cow::Owned(format!("\x1b[36m{prompt}\x1b[0m"))
    }
    fn highlight_hint<'h>(&self, hint: &'h str) -> Cow<'h, str> {
        // The answer is what one looks for; the arguments stay in the background.
        Cow::Owned(format!("\x1b[{}m{hint}\x1b[0m", if hint.starts_with("  = ") { "32" } else { "90" }))
    }
}

impl Validator for Help {}
impl Helper for Help {}

#[cfg(test)]
mod tests {
    use super::*;
    use rustyline::history::History;

    fn help(first: bool) -> Help {
        let mut it = Interp::new();
        it.run("R = 47\nsinus = 1").unwrap();
        Help { session: Rc::new(RefCell::new(it)), first: Cell::new(first) }
    }
    fn beside(h: &Help, line: &str) -> Option<String> {
        let history = FileHistory::new();
        h.hint(line, line.len(), &Context::new(&history as &dyn History)).map(|b| b.0)
    }

    #[test]
    fn the_answer_stands_beside_the_sum() {
        let h = help(true);
        assert_eq!(beside(&h, "0.93*43").as_deref(), Some("  = 39.99"));
        assert_eq!(beside(&h, "R*2").as_deref(), Some("  = 94"));
        assert_eq!(beside(&h, "0.93*"), None);
        assert_eq!(beside(&h, "x = 3"), None);
        assert_eq!(beside(&h, "5 m * 2"), None, "milli or metres: not certain");
        assert_eq!(beside(&h, "5 mm * 2").as_deref(), Some("  = 1 cm"));
        assert_eq!(beside(&help(false), "0.93*43"), None, "a line of a block has no answer");
    }

    #[test]
    fn an_open_call_shows_its_arguments() {
        let h = help(true);
        assert!(beside(&h, "x = linspace(0, ").unwrap().starts_with("   linspace("));
        assert!(beside(&h, "plot(sin(x), ").unwrap().starts_with("   plot("), "the inner call is closed");
        assert_eq!(beside(&h, "print(\"(\")"), None);
        assert_eq!(beside(&h, "mine("), None);
    }

    #[test]
    fn a_block_is_remembered_as_one_piece_with_its_indented_lines() {
        let config = Config::builder().history_ignore_space(true).build();
        let mut p = Prompt { editor: Editor::with_config(config).unwrap(), history: None };
        p.remember("for k in 1 to 2\n  print k\nend");
        p.remember(":quit");
        p.remember(" secret = 1");
        let kept: Vec<&String> = p.editor.history().iter().collect();
        assert_eq!(kept, ["for k in 1 to 2\n  print k\nend"]);
    }

    #[test]
    fn tab_offers_own_names_first_and_then_what_is_used_most() {
        let h = help(true);
        let history = FileHistory::new();
        let (at, found) = h.complete("y = si", 6, &Context::new(&history as &dyn History)).unwrap();
        let names: Vec<&str> = found.iter().map(|p| p.replacement.as_str()).collect();
        assert_eq!((at, &names[..2]), (4, &["sinus", "sin"][..]));
        assert!(names.contains(&"signal"));
    }
}
