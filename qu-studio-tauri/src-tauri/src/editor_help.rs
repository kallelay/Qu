//! Help while typing: completion, the text on hover, the arguments of a call,
//! and what is wrong with the script.
//!
//! All of it comes from `qu lsp`, the language server that ships inside `qu`
//! and that other editors use too, so Studio says what they say. One process
//! serves the window; it is started at the first question and started again
//! when it is gone.

use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError};
use crate::ai::typing::{Function, Language, Problem, Ran};
use crate::ai::wire::{Stop, STOPPED};
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;
use tauri::State;

/// Answers take milliseconds; this is for a process that hangs.
const PATIENCE: Duration = Duration::from_secs(5);

struct Server {
    child: Child,
    input: ChildStdin,
    answers: Receiver<Value>,
    asked: i64,
    /// The text the server has, and the address it knows it by.
    has: Option<(String, String)>,
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn one_message(from: &mut impl BufRead) -> Option<Value> {
    let mut length = 0;
    loop {
        let mut line = String::new();
        if from.read_line(&mut line).ok()? == 0 {
            return None;
        }
        match line.trim() {
            "" => break,
            l => {
                if let Some((name, n)) = l.split_once(':') {
                    if name.eq_ignore_ascii_case("content-length") {
                        length = n.trim().parse().ok()?;
                    }
                }
            }
        }
    }
    let mut body = vec![0; length];
    from.read_exact(&mut body).ok()?;
    serde_json::from_slice(&body).ok()
}

impl Server {
    fn start(mut command: Command) -> Result<Server, String> {
        let mut child = hidden(&mut command)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("Qu's editor help did not start: {e}"))?;
        let (input, output) = (child.stdin.take().unwrap(), child.stdout.take().unwrap());
        let (tell, answers) = channel();
        std::thread::spawn(move || {
            let mut from = BufReader::new(output);
            while let Some(m) = one_message(&mut from) {
                if tell.send(m).is_err() {
                    break;
                }
            }
        });
        let mut s = Server { child, input, answers, asked: 0, has: None };
        s.ask("initialize", json!({"processId": std::process::id(), "rootUri": null, "capabilities": {}}))?;
        s.send(&json!({"jsonrpc": "2.0", "method": "initialized", "params": {}}))?;
        Ok(s)
    }

    fn send(&mut self, message: &Value) -> Result<(), String> {
        let body = message.to_string();
        write!(self.input, "Content-Length: {}\r\n\r\n{body}", body.len())
            .and_then(|_| self.input.flush())
            .map_err(|e| e.to_string())
    }

    /// The next message for which `wanted` has an answer.
    fn wait<T>(&mut self, wanted: impl Fn(&Value) -> Option<T>) -> Result<T, String> {
        loop {
            match self.answers.recv_timeout(PATIENCE) {
                Ok(m) => {
                    if let Some(t) = wanted(&m) {
                        return Ok(t);
                    }
                }
                Err(RecvTimeoutError::Timeout) => return Err("Qu's editor help does not answer.".into()),
                Err(RecvTimeoutError::Disconnected) => return Err("Qu's editor help has ended.".into()),
            }
        }
    }

    fn ask(&mut self, method: &str, params: Value) -> Result<Value, String> {
        self.asked += 1;
        let id = self.asked;
        self.send(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}))?;
        self.wait(|m| (m["id"] == json!(id)).then(|| m["result"].clone()))
    }

    /// Gives the server the text. Each new text is answered with what is wrong
    /// with it; that answer is returned.
    fn read(&mut self, uri: &str, text: &str) -> Result<Option<Value>, String> {
        if self.has.as_ref().is_some_and(|(u, t)| u == uri && t == text) {
            return Ok(None);
        }
        self.has = None;
        self.asked += 1;
        let version = self.asked;
        self.send(&json!({"jsonrpc": "2.0", "method": "textDocument/didOpen", "params": {
            "textDocument": {"uri": uri, "languageId": "qu", "version": version, "text": text}}}))?;
        let found = self.wait(|m| {
            (m["method"] == "textDocument/publishDiagnostics" && m["params"]["version"] == json!(version))
                .then(|| m["params"]["diagnostics"].clone())
        })?;
        self.has = Some((uri.to_string(), text.to_string()));
        Ok(Some(found))
    }

    fn help(&mut self, q: &Question) -> Result<Value, String> {
        let uri = address(q.path.as_deref());
        if q.what == "check" {
            self.has = None;
            return Ok(self.read(&uri, &q.text)?.unwrap_or_default());
        }
        let method = match q.what.as_str() {
            "completion" => "textDocument/completion",
            "hover" => "textDocument/hover",
            "signature" => "textDocument/signatureHelp",
            other => return Err(format!("unknown kind of help: {other}")),
        };
        self.read(&uri, &q.text)?;
        self.ask(method, json!({"textDocument": {"uri": uri}, "position": {"line": q.line, "character": q.character}}))
    }
}

/// The `file:` address of a saved script: imports are looked for beside it.
fn address(path: Option<&str>) -> String {
    let Some(path) = path.filter(|p| !p.is_empty()) else { return "untitled:script.qu".into() };
    let mut uri = String::from("file://");
    if !path.starts_with(['/', '\\']) {
        uri.push('/');
    }
    for b in path.replace('\\', "/").bytes() {
        match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'/' | b':' | b'.' | b'-' | b'_' | b'~' => uri.push(b as char),
            _ => uri.push_str(&format!("%{b:02X}")),
        }
    }
    uri
}

#[derive(serde::Deserialize)]
pub struct Question {
    /// `completion`, `hover`, `signature` or `check`.
    what: String,
    text: String,
    /// 0-based; the character counts UTF-16 units, as the editor does.
    #[serde(default)]
    line: u32,
    #[serde(default)]
    character: u32,
    path: Option<String>,
}

/// One for the whole app; clones share the process.
#[derive(Clone, Default)]
pub struct EditorHelp(Arc<Mutex<Option<Server>>>, Arc<OnceLock<Arc<Vec<Function>>>>);

impl EditorHelp {
    fn answer(&self, q: &Question, program: impl Fn() -> Command) -> Result<Value, String> {
        let mut held = self.0.lock().unwrap_or_else(|p| p.into_inner());
        let had = held.is_some();
        loop {
            if held.is_none() {
                *held = Some(Server::start(program())?);
            }
            match held.as_mut().unwrap().help(q) {
                Ok(v) => return Ok(v),
                Err(e) => {
                    let fresh = !had || held.as_ref().unwrap().asked <= 3;
                    *held = None;
                    if fresh {
                        return Err(e);
                    }
                }
            }
        }
    }

}

/// For the AI features.
impl Language for EditorHelp {
    fn check(&self, text: &str, path: Option<&str>) -> Option<Vec<Problem>> {
        let q = Question { what: "check".into(), text: text.into(), line: 0, character: 0, path: path.map(Into::into) };
        problems(&self.answer(&q, || qu("lsp")).ok()?)
    }

    fn functions(&self) -> Arc<Vec<Function>> {
        let read = || {
            let mut c = qu("docs");
            let out = hidden(&mut c).arg("--json").stderr(Stdio::null()).output().ok()?;
            let list: Vec<Value> = serde_json::from_slice(&out.stdout).ok()?;
            let text = |v: &Value, k: &str| v[k].as_str().unwrap_or("").to_string();
            let mut all: Vec<Function> =
                list.iter().map(|v| Function {
                    name: text(v, "name"),
                    signature: text(v, "signature"),
                    summary: text(v, "summary"),
                    common: v["common"].as_u64().map(|n| n as u32),
                }).collect();
            all.sort_by(|a, b| a.name.cmp(&b.name));
            Some(Arc::new(all))
        };
        self.1.get_or_init(|| read().unwrap_or_default()).clone()
    }

    fn run(&self, args: &[String], folder: Option<&Path>, stop: &Stop) -> Result<Ran, String> {
        let mut c = qu(&args[0]);
        hidden(&mut c).args(&args[1..]);
        if let Some(d) = folder {
            c.current_dir(d);
        }
        run_until(c, stop)
    }
}

/// Runs a program to its end, or until the user presses Stop.
fn run_until(mut c: Command, stop: &Stop) -> Result<Ran, String> {
    let mut child = c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| format!("Qu cannot be started: {e}"))?;
    // Read all the time: a full pipe would hold the program up. A script that
    // prints without end must not fill the memory, so only the last part is kept.
    fn last_part(mut from: impl Read + Send + 'static) -> std::thread::JoinHandle<String> {
        const KEEP: usize = 4 << 20;
        std::thread::spawn(move || {
            let (mut all, mut piece) = (Vec::new(), vec![0; 1 << 16]);
            while let Ok(n @ 1..) = from.read(&mut piece) {
                all.extend_from_slice(&piece[..n]);
                if all.len() > 2 * KEEP {
                    all.drain(..all.len() - KEEP);
                }
            }
            String::from_utf8_lossy(&all).into_owned()
        })
    }
    let (out, errors) = (last_part(child.stdout.take().unwrap()), last_part(child.stderr.take().unwrap()));
    let ended = loop {
        if stop.stopped() {
            let _ = child.kill();
            let _ = child.wait();
            return Err(STOPPED.into());
        }
        match child.try_wait() {
            Ok(Some(s)) => break s,
            Ok(None) => std::thread::sleep(Duration::from_millis(20)),
            Err(e) => return Err(format!("Qu cannot be watched: {e}")),
        }
    };
    Ok(Ran { ok: ended.success(), out: out.join().unwrap_or_default(), errors: errors.join().unwrap_or_default() })
}

fn problems(found: &Value) -> Option<Vec<Problem>> {
    let at = |v: &Value, k: &str| v["range"]["start"][k].as_u64().unwrap_or(0) as usize;
    Some(
        found
            .as_array()?
            .iter()
            .map(|v| Problem {
                kind: v["code"].as_str().unwrap_or("").to_string(),
                message: v["message"].as_str().unwrap_or("").to_string(),
                line: at(v, "line"),
                character: at(v, "character"),
            })
            .collect(),
    )
}

/// Without the console window Windows opens for a command-line program.
fn hidden(c: &mut Command) -> &mut Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000);
    }
    c
}

/// The `qu` that comes with Studio.
fn qu(what: &str) -> Command {
    // Tests name the `qu` they mean: the one on PATH may be any version.
    #[cfg(test)]
    if let Some(bin) = std::env::var_os("QU_BIN") {
        let mut c = Command::new(bin);
        c.arg(what);
        return c;
    }
    let mut c: Command = match tauri::api::process::Command::new_sidecar("qu") {
        Ok(c) => c.into(),
        Err(_) => Command::new(crate::find_qu_executable().unwrap_or_else(|| crate::QU_EXE_NAME.into())),
    };
    c.arg(what);
    c
}

#[tauri::command(async)]
pub fn editor_help(state: State<'_, EditorHelp>, question: Question) -> Result<Value, String> {
    state.answer(&question, || qu("lsp"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_of_files() {
        assert_eq!(address(None), "untitled:script.qu");
        assert_eq!(address(Some("D:\\my work\\ä.qu")), "file:///D:/my%20work/%C3%A4.qu");
        assert_eq!(address(Some("/home/a/b.qu")), "file:///home/a/b.qu");
    }

    #[test]
    fn messages_are_read_by_their_length() {
        // `ä` is two bytes, and the length counts bytes.
        let two = "Content-Length: 7\r\n\r\n{\"a\":1}Content-Length: 10\r\nX: y\r\n\r\n{\"b\":\"ä\"}";
        let mut from = std::io::Cursor::new(two.as_bytes());
        assert_eq!(one_message(&mut from), Some(json!({"a": 1})));
        assert_eq!(one_message(&mut from), Some(json!({"b": "ä"})));
        assert_eq!(one_message(&mut from), None);
    }

    /// With a real `qu`: "Make faster" from the first run to the offer, and Stop.
    #[test]
    fn a_real_qu_measures_compares_and_stops() {
        use crate::ai::faster::{compare, measure, Outcome};
        if std::env::var_os("QU_BIN").is_none() {
            eprintln!("skipped: QU_BIN is not set");
            return;
        }
        let dir = std::env::temp_dir().join(format!("qu-faster-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("helper.qu"), "function f(x)\n    return x^2 + sin(x)\nend\n").unwrap();
        let path = dir.join("mine.qu").to_string_lossy().into_owned();
        let begin = "import \"helper.qu\"\nx = linspace(0, 10, 200000)\n";
        let end = "touch(\"left.txt\")\nprint(sum(y))\n";
        let old = format!("{begin}y = zeros(200000)\nfor k in 0 to 199999\n    y[k] = f(x[k])\nend\n{end}");
        let (qu, stop) = (EditorHelp::default(), Stop::default());
        let m = measure(&qu, &old, Some(&path), &stop).unwrap();
        assert!(m.worth && m.times.contains("line 5: ") && m.times.contains("function f: "), "{m:?}");
        let faster = compare(&qu, &old, &format!("{begin}y = f(x)\n{end}"), (m.seconds, m.memory), Some(&path), &stop).unwrap();
        assert!(matches!(&faster, Outcome::Offer(f) if f.new < f.old && f.gone == ["k"]), "{faster:?}");
        let wrong = compare(&qu, &old, &format!("{begin}y = f(x) + 1\n{end}"), (m.seconds, m.memory), Some(&path), &stop).unwrap();
        assert!(matches!(&wrong, Outcome::Not(s, Some(_)) if s.contains("other results")), "{wrong:?}");
        let broken = compare(&qu, &old, &format!("{begin}y = g(x)\n{end}"), (m.seconds, m.memory), Some(&path), &stop).unwrap();
        assert!(matches!(&broken, Outcome::Not(s, Some(_)) if s.contains("stops with an error") && !s.contains("qu-studio-faster")), "{broken:?}");
        assert!(!dir.join("left.txt").exists(), "a run for measuring wrote a file");
        let e = measure(&qu, "exec(\"notepad\", [])", Some(&path), &stop).unwrap_err();
        assert!(e.starts_with("The script uses `exec`"), "{e}");
        // Stop ends the program at once
        let later = stop.clone();
        std::thread::spawn(move || { std::thread::sleep(Duration::from_millis(700)); later.stop(); });
        let from = std::time::Instant::now();
        assert_eq!(measure(&qu, "while true\n    x = 1\nend", None, &stop).unwrap_err(), STOPPED);
        assert!(from.elapsed() < Duration::from_secs(5));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// With a real `qu` (QU_BIN names it): all four kinds of help, and a new
    /// process after the old one is gone.
    #[test]
    fn a_real_server_answers_and_is_started_again() {
        let Some(qu) = std::env::var_os("QU_BIN") else {
            eprintln!("skipped: QU_BIN is not set");
            return;
        };
        let start = || {
            let mut c = Command::new(&qu);
            c.arg("lsp");
            c
        };
        let help = EditorHelp::default();
        let ask = |what: &str, text: &str, line, character| {
            help.answer(&Question { what: what.into(), text: text.into(), line, character, path: None }, start).unwrap()
        };
        let labels = |v: Value| v["items"].as_array().unwrap().iter().map(|i| i["label"].as_str().unwrap().to_string()).collect::<Vec<_>>();
        assert!(labels(ask("completion", "x = linsp", 0, 9)).contains(&"linspace".to_string()));
        assert!(ask("hover", "b = butter(4)", 0, 6)["contents"]["value"].as_str().unwrap().contains("butter("));
        assert_eq!(ask("signature", "b = butter(4, ", 0, 14)["activeParameter"], 1);
        let found = ask("check", "y = sinn(2)", 0, 0);
        assert!(found[0]["message"].as_str().unwrap().contains("unknown function `sinn`"), "{found}");
        assert_eq!(ask("check", "y = sin(2)", 0, 0), json!([]));

        help.0.lock().unwrap().as_mut().unwrap().child.kill().unwrap();
        std::thread::sleep(Duration::from_millis(100));
        assert!(labels(ask("completion", "x = linsp", 0, 9)).contains(&"linspace".to_string()));
    }
}
