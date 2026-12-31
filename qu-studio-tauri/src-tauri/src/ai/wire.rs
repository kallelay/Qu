//! Talks to the services. One request, one thread, the answer in pieces.
//!
//! Three protocols: Ollama's own (JSON lines), OpenAI's chat completions (also
//! spoken by LM Studio, llama.cpp and others) and Anthropic's messages, the two
//! last as server-sent events. Everything a service says about a failure is
//! passed on in plain words, never with the key in it.

use super::settings::{Connection, Kind};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// The API version of `POST /v1/messages` this code is written for.
pub const ANTHROPIC_VERSION: &str = "2026-10-21";
/// A model on this PC may first have to be read from disk, which can take minutes.
const WAIT_LOCAL: u64 = 600;
const WAIT_HOSTED: u64 = 180;
/// No answer is this long; a server that sends more is broken.
const MOST_BYTES: u64 = 32 << 20;

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Turn {
    /// `user` or `assistant`.
    pub role: String,
    pub text: String,
}

pub struct Call<'a> {
    pub to: &'a Connection,
    pub key: Option<&'a str>,
    pub model: &'a str,
    pub system: &'a str,
    pub turns: &'a [Turn],
    /// Text before and after the gap, for a model that fills gaps (Ollama).
    pub fill: Option<(&'a str, &'a str)>,
    /// Where a text for a gap ends: at the end of the line, or at an empty one.
    pub until: &'a str,
    /// Most tokens the answer may have, thinking included.
    pub longest: u32,
    /// Ollama: tokens of input and answer together.
    pub context: u32,
    /// Ollama: `None` for a model that cannot think.
    pub think: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Default, serde::Serialize)]
pub struct Used {
    pub input: u64,
    pub output: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Finish {
    Done,
    /// Reached the longest answer allowed: the text is not complete.
    Cut,
    Refused(String),
}

#[derive(Debug)]
pub struct Answer {
    pub text: String,
    pub finish: Finish,
    /// `None` when the service did not say.
    pub used: Option<Used>,
}

pub enum Progress<'a> {
    Text(&'a str),
    Thinking,
}

/// Ends a request from another thread, also while it waits for the first word:
/// the connection is closed, so the service stops working on it too.
#[derive(Clone, Default)]
pub struct Stop(Arc<(AtomicBool, Mutex<Option<ureq::Agent>>)>);

impl Stop {
    pub fn stop(&self) {
        self.0 .0.store(true, Ordering::SeqCst);
        if let Some(a) = self.0 .1.lock().unwrap().as_ref() {
            a.clone().shutdown();
        }
    }
    pub fn stopped(&self) -> bool {
        self.0 .0.load(Ordering::SeqCst)
    }
    fn watch(&self, agent: &ureq::Agent) {
        *self.0 .1.lock().unwrap() = Some(agent.clone());
        if self.stopped() {
            agent.clone().shutdown();
        }
    }
}

pub const STOPPED: &str = "Stopped.";

fn agent(to: &Connection, whole: Option<Duration>) -> ureq::Agent {
    let wait = to.wait_seconds.filter(|s| *s > 0).unwrap_or(if to.local() { WAIT_LOCAL } else { WAIT_HOSTED });
    let mut c = ureq::Agent::config_builder()
        .http_status_as_error(false)
        // A redirect would carry the key and the code to an address nobody chose.
        .max_redirects(0)
        .max_redirects_will_error(false)
        .user_agent("Qu Studio")
        // Compressed pieces can be held back until a block is full.
        .accept_encoding("identity")
        .timeout_connect(Some(Duration::from_secs(10)))
        .timeout_per_write(Some(Duration::from_secs(60)))
        .timeout_per_read(Some(Duration::from_secs(wait)))
        .timeout_global(whole);
    if to.local() {
        c = c.proxy(None);
    }
    c.build().into()
}

/// The address and the exact body that will be sent.
pub fn request(c: &Call) -> (String, Value) {
    let base = c.to.base();
    let turns = |system: bool| -> Vec<Value> {
        let first = (system && !c.system.is_empty()).then(|| json!({"role": "system", "content": c.system}));
        first.into_iter().chain(c.turns.iter().map(|t| json!({"role": t.role, "content": t.text}))).collect()
    };
    match c.to.kind {
        Kind::Ollama => {
            // `truncate: false`: without it Ollama drops the beginning of a text
            // that is too long and answers as if nothing had happened.
            let options = json!({"num_predict": c.longest, "num_ctx": c.context});
            if let Some((before, after)) = c.fill {
                let mut b = json!({"model": c.model, "stream": true, "truncate": false, "prompt": before, "options": options});
                if !after.is_empty() {
                    b["suffix"] = json!(after);
                }
                if !c.until.is_empty() {
                    b["options"]["stop"] = json!([c.until]);
                }
                return (format!("{base}/api/generate"), b);
            }
            let mut b = json!({"model": c.model, "stream": true, "truncate": false, "messages": turns(true), "options": options});
            if let Some(t) = c.think {
                b["think"] = json!(t);
            }
            (format!("{base}/api/chat"), b)
        }
        Kind::Openai | Kind::Compatible => {
            let mut b = json!({"model": c.model, "stream": true, "stream_options": {"include_usage": true}, "messages": turns(true)});
            // OpenAI's newer models refuse the old name; other servers know only that one.
            b[if c.to.kind == Kind::Openai { "max_completion_tokens" } else { "max_tokens" }] = json!(c.longest);
            (format!("{base}/chat/completions"), b)
        }
        Kind::Anthropic => {
            let mut b = json!({"model": c.model, "stream": true, "max_tokens": c.longest, "messages": turns(false)});
            if !c.system.is_empty() {
                b["system"] = json!(c.system);
            }
            (format!("{base}/messages"), b)
        }
    }
}

fn headers(to: &Connection, key: Option<&str>) -> Vec<(&'static str, String)> {
    let mut h = vec![];
    if to.kind == Kind::Anthropic {
        h.push(("anthropic-version", ANTHROPIC_VERSION.to_string()));
    }
    if let Some(k) = key {
        h.push(match to.kind {
            Kind::Anthropic => ("x-api-key", k.to_string()),
            _ => ("Authorization", format!("Bearer {k}")),
        });
    }
    h
}

/// The message inside a service's error answer, or the start of the answer.
/// It never holds the key, whoever wrote it. The key is taken out of the whole
/// text: a text that is shortened first can end in the middle of it.
fn their_words(body: &str, key: Option<&str>) -> String {
    let v: Value = serde_json::from_str(body).unwrap_or(Value::Null);
    let said = v["error"]["message"].as_str().or(v["error"].as_str()).or(v["message"].as_str());
    let mut said = said.unwrap_or(if body.trim_start().starts_with('<') { "" } else { body }).to_string();
    if let Some(k) = key.filter(|k| !k.is_empty()) {
        // As it is, and as it stands in JSON that was not taken apart.
        let in_json = serde_json::to_string(k).unwrap_or_default();
        said = said.replace(k, "(key)").replace(in_json.trim_matches('"'), "(key)");
    }
    let mut s: String = said.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(300).collect();
    if !s.is_empty() && !s.ends_with('.') {
        s.push('.');
    }
    s
}

fn refused(to: &Connection, status: u16, body: &str, key: Option<&str>) -> String {
    let host = to.host();
    let what = match status {
        300..=399 => format!("{host} answered with a redirect. Enter the address it points to."),
        401 => format!("{host} did not accept the key."),
        402 => format!("{host} asks for payment."),
        403 => format!("{host} does not allow this."),
        404 => format!("{host} does not know this address or model."),
        413 => format!("The text is too long for {host}."),
        429 => format!("{host} refuses more requests for now (limit or credit)."),
        500..=599 => format!("{host} has a problem or is busy. Try again in a moment."),
        _ => format!("{host} refused the request (HTTP {status})."),
    };
    let said = their_words(body, key);
    if said.is_empty() { what } else { format!("{what} It says: {said}") }
}

/// A name that no server knows. Windows has numbers for it (11001 to 11004),
/// the others only a text; the kind is "uncategorized" on all of them.
fn no_such_name(e: &std::io::Error) -> bool {
    matches!(e.raw_os_error(), Some(11001..=11004)) || e.to_string().contains("lookup address")
}

fn unreachable(to: &Connection, e: &ureq::Error) -> String {
    let host = to.host();
    match e {
        ureq::Error::Timeout(ureq::Timeout::Connect | ureq::Timeout::Resolve) | ureq::Error::Io(_) | ureq::Error::HostNotFound | ureq::Error::ConnectionFailed
            if to.local() =>
        {
            if to.kind == Kind::Ollama {
                format!("Ollama does not answer at {host}. Start it, then try again.")
            } else {
                format!("Nothing answers at {host}. Start {} and its server, then try again.", to.name)
            }
        }
        ureq::Error::Timeout(ureq::Timeout::Connect | ureq::Timeout::Resolve) => format!("{host} cannot be reached."),
        ureq::Error::Timeout(_) => format!("{host} did not answer in time. You can allow more time in the AI settings (More options)."),
        ureq::Error::Io(io) if no_such_name(io) => unreachable(to, &ureq::Error::HostNotFound),
        ureq::Error::HostNotFound => format!("There is no computer named {host}, or this PC has no internet connection."),
        // Only the kind of failure: the text of an unknown error is not ours to vouch for.
        ureq::Error::Io(io) => format!("The connection to {host} failed ({}).", io.kind()),
        ureq::Error::Tls(_) | ureq::Error::Rustls(_) => format!("The encrypted connection to {host} failed: its certificate is not trusted."),
        _ => format!("The connection to {host} failed."),
    }
}

/// Reads one line, however long it takes; `None` at the end.
fn line(r: &mut impl BufRead) -> std::io::Result<Option<String>> {
    let mut b = vec![];
    if r.read_until(b'\n', &mut b)? == 0 {
        return Ok(None);
    }
    Ok(Some(String::from_utf8_lossy(&b).trim_end_matches(['\n', '\r']).to_string()))
}

/// What one message of a service means.
#[derive(Default)]
struct Piece {
    text: String,
    thinking: bool,
    finish: Option<Finish>,
    input: Option<u64>,
    output: Option<u64>,
    error: Option<String>,
    /// Nothing follows.
    last: bool,
}

fn read_piece(kind: Kind, v: &Value, key: Option<&str>) -> Piece {
    let mut p = Piece::default();
    if !v["error"].is_null() {
        p.error = Some(their_words(&v.to_string(), key));
        return p;
    }
    let text = |v: &Value| v.as_str().unwrap_or("").to_string();
    match kind {
        Kind::Ollama => {
            p.text = text(&v["message"]["content"]) + &text(&v["response"]);
            p.thinking = !text(&v["message"]["thinking"]).is_empty();
            p.input = v["prompt_eval_count"].as_u64();
            p.output = v["eval_count"].as_u64();
            if v["done"] == json!(true) {
                p.finish = Some(if v["done_reason"] == json!("length") { Finish::Cut } else { Finish::Done });
                p.last = true;
            }
        }
        Kind::Openai | Kind::Compatible => {
            let c = &v["choices"][0];
            // `message` when a server ignores `stream` and sends the answer at once.
            let d = if c["delta"].is_object() { &c["delta"] } else { &c["message"] };
            p.text = text(&d["content"]);
            p.thinking = !text(&d["reasoning_content"]).is_empty() || !text(&d["reasoning"]).is_empty();
            p.finish = match c["finish_reason"].as_str() {
                None => None,
                Some("length") => Some(Finish::Cut),
                Some("content_filter") => Some(Finish::Refused(String::new())),
                Some(_) => Some(Finish::Done),
            };
            let no = text(&d["refusal"]);
            if !no.is_empty() {
                p.finish = Some(Finish::Refused(no));
            }
            p.input = v["usage"]["prompt_tokens"].as_u64();
            p.output = v["usage"]["completion_tokens"].as_u64();
        }
        Kind::Anthropic => match v["type"].as_str().unwrap_or("") {
            "message_start" => {
                let u = &v["message"]["usage"];
                let n = |k: &str| u[k].as_u64().unwrap_or(0);
                p.input = Some(n("input_tokens") + n("cache_creation_input_tokens") + n("cache_read_input_tokens"));
            }
            "content_block_start" => {
                p.thinking = v["content_block"]["type"].as_str().unwrap_or("").contains("thinking");
                p.text = text(&v["content_block"]["text"]);
            }
            "content_block_delta" => {
                p.text = text(&v["delta"]["text"]);
                p.thinking = v["delta"]["type"] == json!("thinking_delta");
            }
            "message_delta" => {
                p.output = v["usage"]["output_tokens"].as_u64();
                p.finish = v["delta"]["stop_reason"].as_str().map(|r| match r {
                    "max_tokens" | "model_context_window_exceeded" => Finish::Cut,
                    "refusal" => Finish::Refused(text(&v["delta"]["stop_details"]["explanation"])),
                    _ => Finish::Done,
                });
            }
            "message_stop" => p.last = true,
            _ => {}
        },
    }
    p
}

/// Some models write their reasoning into the answer, between `<think>` marks
/// at the start. It is not part of the answer.
#[derive(Default)]
struct Reasoning {
    held: String,
    inside: bool,
    over: bool,
}

impl Reasoning {
    /// The part of `text` that belongs to the answer.
    fn pass(&mut self, text: &str) -> String {
        const OPEN: &str = "<think>";
        const CLOSE: &str = "</think>";
        if self.over {
            return text.to_string();
        }
        self.held.push_str(text);
        if !self.inside {
            let start = self.held.trim_start();
            if start.starts_with(OPEN) {
                self.inside = true;
            } else if OPEN.starts_with(start) {
                return String::new(); // too early to tell
            } else {
                self.over = true;
                return std::mem::take(&mut self.held);
            }
        }
        match self.held.find(CLOSE) {
            Some(i) => {
                self.over = true;
                let rest = self.held[i + CLOSE.len()..].trim_start().to_string();
                self.held.clear();
                rest
            }
            None => String::new(),
        }
    }
    /// Text that was held back because it could have been a mark.
    fn rest(&mut self) -> String {
        if self.inside || self.over { String::new() } else { std::mem::take(&mut self.held) }
    }
}

/// Sends the request and hands on the answer as it comes.
pub fn run(c: &Call, stop: &Stop, tell: &mut dyn FnMut(Progress)) -> Result<Answer, String> {
    let agent = agent(c.to, None);
    stop.watch(&agent);
    let (url, body) = request(c);
    let ended = |e: String| if stop.stopped() { STOPPED.to_string() } else { e };
    let mut r = agent.post(&url);
    for (k, v) in headers(c.to, c.key) {
        r = r.header(k, v);
    }
    let answer = r.send_json(&body).map_err(|e| ended(unreachable(c.to, &e)))?;
    let status = answer.status().as_u16();
    if !answer.status().is_success() {
        let mut said = String::new();
        let _ = answer.into_body().into_reader().take(20_000).read_to_string(&mut said);
        return Err(ended(refused(c.to, status, &said, c.key)));
    }

    let mut from = BufReader::new(answer.into_body().into_reader().take(MOST_BYTES));
    let (mut text, mut finish, mut input, mut output) = (String::new(), None, None, None);
    let mut reasoning = Reasoning::default();
    // An answer sent in one piece, over several lines, by a server that ignores `stream`.
    let mut whole = String::new();
    // Whether anything came that this kind of service would say.
    let mut spoke = false;
    loop {
        let next = line(&mut from).map_err(|e| {
            ended(if matches!(e.kind(), std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock) || e.to_string().contains("timeout") {
                unreachable(c.to, &ureq::Error::Timeout(ureq::Timeout::RecvBody))
            } else {
                format!("The connection to {} broke off before the answer was complete.", c.to.host())
            })
        })?;
        if stop.stopped() {
            return Err(STOPPED.into());
        }
        let Some(next) = next else { break };
        let data = match (c.to.kind, next.strip_prefix("data:")) {
            (Kind::Ollama, _) => next.as_str(),
            (_, Some(d)) => d.trim(),
            (_, None) => {
                spoke |= next.starts_with(':') || next.starts_with("event:");
                if !whole.is_empty() || next.trim_start().starts_with('{') {
                    whole.push_str(&next);
                }
                continue;
            }
        };
        if data.is_empty() {
            continue;
        }
        spoke = true;
        if data == "[DONE]" {
            // Said to be complete, even by a server that gives no reason for the end.
            finish = finish.or(Some(Finish::Done));
            break;
        }
        let v: Value = serde_json::from_str(data).map_err(|_| match c.to.kind {
            Kind::Ollama => not_like(c.to),
            _ => format!("{} sent an answer that Qu Studio cannot read.", c.to.host()),
        })?;
        let p = read_piece(c.to.kind, &v, c.key);
        if let Some(e) = p.error {
            return Err(format!("{} stopped with an error: {e}", c.to.host()));
        }
        let part = if p.text.is_empty() { String::new() } else { reasoning.pass(&p.text) };
        if !part.is_empty() {
            text.push_str(&part);
            tell(Progress::Text(&part));
        } else if p.thinking || reasoning.inside && !reasoning.over {
            tell(Progress::Thinking);
        }
        finish = p.finish.or(finish);
        input = p.input.or(input);
        output = p.output.or(output);
        if p.last {
            break;
        }
    }
    if finish.is_none() && !whole.is_empty() {
        if let Ok(v) = serde_json::from_str::<Value>(&whole) {
            let p = read_piece(c.to.kind, &v, c.key);
            if let Some(e) = p.error {
                return Err(format!("{} stopped with an error: {e}", c.to.host()));
            }
            spoke = !v["choices"].is_null();
            text.push_str(&reasoning.pass(&p.text));
            (finish, input, output) = (p.finish, p.input, p.output);
        }
    }
    if !spoke {
        return Err(not_like(c.to)); // the page of a router, for example
    }
    let rest = reasoning.rest();
    if !rest.is_empty() {
        text.push_str(&rest);
        tell(Progress::Text(&rest));
    }
    let Some(finish) = finish else {
        return Err(format!("The connection to {} broke off before the answer was complete.", c.to.host()));
    };
    let used = match (input, output) {
        (None, None) => None,
        (i, o) => Some(Used { input: i.unwrap_or(0), output: o.unwrap_or(0) }),
    };
    Ok(Answer { text, finish, used })
}

/// Something answers at the address, but no language model.
fn not_like(to: &Connection) -> String {
    let what = if to.kind == Kind::Ollama { "Ollama" } else { "a language model service" };
    format!("{} answers, but not like {what}. Check the address.", to.host())
}

// ---- Which models does a service have? ----

#[derive(Debug, Clone, PartialEq, Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Model {
    pub id: String,
    pub label: String,
    /// Tokens it can read, when the service says so.
    pub context: Option<u32>,
    /// Can fill a gap between two pieces of text: good for suggestions while typing.
    pub fills: bool,
    /// Can answer questions; a bare completion model cannot.
    pub chats: bool,
    pub thinks: bool,
    /// Ollama hands questions to this model on to another computer, usually `ollama.com`.
    pub away: Option<String>,
}

/// Where a model of an Ollama really runs, when it is one of its cloud models:
/// Ollama on this PC takes the text and sends it on.
pub fn away(model: &str, remote_host: Option<&str>) -> Option<String> {
    let named = remote_host.map(str::trim).filter(|h| !h.is_empty()).map(|h| {
        url::Url::parse(h).ok().and_then(|u| u.host_str().map(str::to_string)).unwrap_or_else(|| h.to_string())
    });
    let m = model.trim();
    named.or_else(|| (m.ends_with("-cloud") || m.ends_with(":cloud")).then(|| "ollama.com".to_string()))
}

fn get(to: &Connection, key: Option<&str>, url: &str, wait: Duration) -> Result<Value, String> {
    let agent = agent(to, Some(wait));
    let mut r = agent.get(url);
    for (k, v) in headers(to, key) {
        r = r.header(k, v);
    }
    let answer = r.call().map_err(|e| unreachable(to, &e))?;
    let status = answer.status().as_u16();
    let ok = answer.status().is_success();
    let mut said = String::new();
    let read = answer.into_body().into_reader().take(MOST_BYTES).read_to_string(&mut said);
    if !ok {
        return Err(refused(to, status, &said, key));
    }
    read.ok()
        .and_then(|_| serde_json::from_str(&said).ok())
        .ok_or_else(|| not_like(to))
}

/// OpenAI's list does not say what a model is for, so this goes by name. It can
/// be wrong either way; the model box takes any name.
fn is_openai_chat(id: &str) -> bool {
    let id = id.to_ascii_lowercase();
    let family = id.starts_with("gpt-") || id.starts_with("chatgpt-") || (id.starts_with('o') && id[1..].starts_with(|c: char| c.is_ascii_digit()));
    const OTHER: &[&str] = &[
        "embedding", "whisper", "tts", "dall-e", "image", "moderation", "realtime", "audio", "transcribe", "search", "davinci",
        "babbage", "instruct", "sora", "computer-use",
    ];
    family && !OTHER.iter().any(|x| id.contains(x))
}

pub fn models(to: &Connection, key: Option<&str>, wait: Duration) -> Result<Vec<Model>, String> {
    let base = to.base();
    let text = |v: &Value| v.as_str().unwrap_or("").to_string();
    let list = |v: &Value, k: &str| -> Result<Vec<Value>, String> {
        v[k].as_array().cloned().ok_or_else(|| format!("{} answers, but sent no list of models. Check the address.", to.host()))
    };
    match to.kind {
        Kind::Ollama => {
            let v = get(to, key, &format!("{base}/api/tags"), wait)?;
            Ok(list(&v, "models")?
                .iter()
                .map(|m| {
                    let can = |w: &str| m["capabilities"].as_array().is_some_and(|a| a.iter().any(|x| x == w));
                    let size = m["size"].as_f64().unwrap_or(0.0) / 1e9;
                    let id = text(&m["name"]);
                    let away = away(&id, m["remote_host"].as_str());
                    let place = match &away {
                        Some(host) => format!("runs at {host}, not on this PC"),
                        None if size > 0.0 => format!("{size:.1} GB"),
                        None => String::new(),
                    };
                    Model {
                        label: [text(&m["details"]["parameter_size"]), place].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", "),
                        away,
                        context: m["details"]["context_length"].as_u64().map(|n| n as u32),
                        fills: can("insert"),
                        chats: !can("embedding") && !id.contains("-base"),
                        thinks: can("thinking"),
                        id,
                    }
                })
                .filter(|m| !m.id.is_empty())
                .collect())
        }
        Kind::Openai | Kind::Compatible => {
            let v = get(to, key, &format!("{base}/models"), wait)?;
            let mut all: Vec<(String, i64)> = list(&v, "data")?.iter().map(|m| (text(&m["id"]), m["created"].as_i64().unwrap_or(0))).collect();
            all.retain(|(id, _)| !id.is_empty() && (to.kind == Kind::Compatible || is_openai_chat(id)));
            all.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
            all.dedup_by(|a, b| a.0 == b.0);
            Ok(all.into_iter().map(|(id, _)| Model { id, chats: true, ..Default::default() }).collect())
        }
        Kind::Anthropic => {
            let (mut out, mut after) = (vec![], String::new());
            // A few pages are more than there are models; never follow pages for ever.
            for _ in 0..5 {
                let v = get(to, key, &format!("{base}/models?limit=1000{after}"), wait)?;
                out.extend(list(&v, "data")?.iter().map(|m| Model {
                    id: text(&m["id"]),
                    label: text(&m["display_name"]),
                    context: m["max_input_tokens"].as_u64().map(|n| n as u32),
                    chats: true,
                    ..Default::default()
                }));
                match (v["has_more"].as_bool(), v["last_id"].as_str()) {
                    (Some(true), Some(id)) if !id.is_empty() => after = format!("&after_id={id}"),
                    _ => break,
                }
            }
            Ok(out)
        }
    }
}

#[cfg(test)]
pub mod mock {
    //! A tiny service on this PC that plays back prepared answers and keeps
    //! what it was asked.
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    pub struct Mock {
        pub url: String,
        pub asked: Arc<Mutex<Vec<String>>>,
        /// Set when the other side closed the connection before the answer was over.
        pub hung_up: Arc<Mutex<bool>>,
    }

    pub enum Reply {
        /// Status, content type, body.
        Full(u16, &'static str, String),
        /// Pieces, with a pause before each.
        Slow(Vec<(u64, String)>),
    }

    fn asked(s: &mut std::net::TcpStream) -> String {
        let (mut got, mut b) = (vec![], [0u8; 4096]);
        loop {
            let n = s.read(&mut b).unwrap_or(0);
            got.extend_from_slice(&b[..n]);
            let t = String::from_utf8_lossy(&got).to_string();
            if let Some(i) = t.find("\r\n\r\n") {
                let len = t.to_lowercase().split("content-length:").nth(1).and_then(|x| x.lines().next().unwrap().trim().parse().ok()).unwrap_or(0usize);
                if got.len() >= i + 4 + len {
                    return t;
                }
            }
            if n == 0 {
                return t;
            }
        }
    }

    pub fn serve(replies: Vec<Reply>) -> Mock {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", l.local_addr().unwrap());
        let (log, hung) = (Arc::new(Mutex::new(vec![])), Arc::new(Mutex::new(false)));
        let (log2, hung2) = (log.clone(), hung.clone());
        std::thread::spawn(move || {
            for r in replies {
                let Ok((mut s, _)) = l.accept() else { return };
                let a = asked(&mut s);
                log2.lock().unwrap().push(a);
                match r {
                    Reply::Full(code, kind, body) => {
                        let _ = write!(s, "HTTP/1.1 {code} X\r\nContent-Type: {kind}\r\nLocation: http://127.0.0.1:9/\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
                    }
                    Reply::Slow(parts) => {
                        let _ = write!(s, "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nTransfer-Encoding: chunked\r\n\r\n");
                        let mut ok = true;
                        for (ms, p) in parts {
                            // Waiting on the socket shows at once when the other side is gone.
                            s.set_read_timeout(Some(Duration::from_millis(ms.max(1)))).unwrap();
                            if matches!(s.read(&mut [0u8; 1]), Ok(0)) || s.write_all(format!("{:x}\r\n{p}\r\n", p.len()).as_bytes()).is_err() {
                                ok = false;
                                break;
                            }
                        }
                        if ok { let _ = s.write_all(b"0\r\n\r\n"); } else { *hung2.lock().unwrap() = true; }
                    }
                }
            }
        });
        Mock { url, asked: log, hung_up: hung }
    }

    pub fn body_of(asked: &str) -> serde_json::Value {
        serde_json::from_str(asked.split_once("\r\n\r\n").unwrap().1).unwrap()
    }

    pub fn sse(events: &[&str]) -> String {
        events.iter().map(|e| format!("event: x\ndata: {e}\n\n")).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::super::settings::connection;
    use super::mock::*;
    use super::*;
    use std::time::Instant;

    fn call<'a>(to: &'a Connection, key: Option<&'a str>, turns: &'a [Turn]) -> Call<'a> {
        Call { to, key, model: "m1", system: "Be brief.", turns, fill: None, until: "", longest: 50, context: 8192, think: None }
    }
    fn hi() -> Vec<Turn> {
        vec![Turn { role: "user".into(), text: "Hallo ä".into() }]
    }
    fn ask(to: &Connection, key: Option<&str>) -> (Result<Answer, String>, String, usize) {
        let (mut seen, mut thoughts) = (String::new(), 0);
        let r = run(&call(to, key, &hi()), &Stop::default(), &mut |p| match p {
            Progress::Text(t) => seen.push_str(t),
            Progress::Thinking => thoughts += 1,
        });
        (r, seen, thoughts)
    }

    /// Talks to a mock in Anthropic's protocol. The kind has a fixed address, so
    /// the pieces are read directly.
    fn read_all(kind: Kind, events: &[&str]) -> (String, Option<Finish>, Used, bool) {
        let (mut t, mut f, mut u, mut last) = (String::new(), None, Used::default(), false);
        for e in events {
            let p = read_piece(kind, &serde_json::from_str(e).unwrap(), None);
            t += &p.text;
            f = p.finish.or(f);
            u.input = p.input.unwrap_or(u.input);
            u.output = p.output.unwrap_or(u.output);
            last |= p.last;
        }
        (t, f, u, last)
    }

    #[test]
    fn ollama_answers_in_json_lines() {
        let m = serve(vec![Reply::Slow(vec![
            (1, "{\"message\":{\"content\":\"\",\"thinking\":\"hm\"},\"done\":false}\n{\"message\":{\"con".into()),
            (5, "tent\":\"Grü\"},\"done\":false}\n".into()),
            (5, "{\"message\":{\"content\":\"ß\"},\"done\":false}\n{\"message\":{\"content\":\"\"},\"done\":true,\"done_reason\":\"stop\",\"prompt_eval_count\":15,\"eval_count\":3}\n".into()),
        ])]);
        let (r, seen, thoughts) = ask(&connection(Kind::Ollama, &m.url), None);
        let r = r.unwrap();
        assert_eq!((r.text.as_str(), seen.as_str(), thoughts), ("Grüß", "Grüß", 1));
        assert_eq!((r.finish, r.used), (Finish::Done, Some(Used { input: 15, output: 3 })));
        let asked = m.asked.lock().unwrap()[0].clone();
        assert!(asked.starts_with("POST /api/chat "), "{asked}");
        assert_eq!(body_of(&asked), json!({"model": "m1", "stream": true, "truncate": false, "options": {"num_predict": 50, "num_ctx": 8192},
            "messages": [{"role": "system", "content": "Be brief."}, {"role": "user", "content": "Hallo ä"}]}));
    }

    #[test]
    fn openai_style_answers_in_events_and_reports_tokens() {
        let m = serve(vec![Reply::Full(200, "text/event-stream", ": hello\n\n".to_string() + &sse(&[
            r#"{"choices":[{"delta":{"role":"assistant","content":""},"finish_reason":null}]}"#,
            r#"{"choices":[{"delta":{"content":"x = "},"finish_reason":null}]}"#,
            r#"{"choices":[{"delta":{"content":"1"},"finish_reason":"length"}]}"#,
            r#"{"choices":[],"usage":{"prompt_tokens":7,"completion_tokens":2}}"#,
        ]) + "data: [DONE]\n\n")]);
        let (r, seen, _) = ask(&connection(Kind::Compatible, &format!("{}/v1", m.url)), Some("sk-abc"));
        let r = r.unwrap();
        assert_eq!((r.text.as_str(), seen.as_str(), r.finish, r.used), ("x = 1", "x = 1", Finish::Cut, Some(Used { input: 7, output: 2 })));
        let asked = m.asked.lock().unwrap()[0].clone();
        assert!(asked.starts_with("POST /v1/chat/completions ") && asked.contains("Bearer sk-abc"), "{asked}");
        assert_eq!(body_of(&asked)["max_tokens"], json!(50));
    }

    #[test]
    fn a_server_that_ignores_streaming_is_read_too() {
        let m = serve(vec![Reply::Full(200, "application/json", "{\n \"choices\": [{\"message\":\n{\"content\": \"whole\"}, \"finish_reason\": \"stop\"}]\n}\n".into())]);
        assert_eq!(ask(&connection(Kind::Compatible, &m.url), None).0.unwrap().text, "whole");
    }

    #[test]
    fn openai_gets_the_name_its_new_models_accept_and_anthropic_its_own_shape() {
        let t = hi();
        let (url, b) = request(&call(&connection(Kind::Openai, ""), None, &t));
        assert_eq!(url, "https://api.openai.com/v1/chat/completions");
        assert_eq!((&b["max_completion_tokens"], &b["max_tokens"]), (&json!(50), &Value::Null));
        let (url, b) = request(&call(&connection(Kind::Anthropic, ""), None, &t));
        assert_eq!(url, "https://api.anthropic.com/v1/messages");
        assert_eq!((&b["system"], &b["max_tokens"], &b["messages"][0]["role"]), (&json!("Be brief."), &json!(50), &json!("user")));
        for gone in ["temperature", "top_p", "top_k", "budget_tokens"] {
            assert!(!b.to_string().contains(gone), "{gone} makes current models refuse the request");
        }
        let h = headers(&connection(Kind::Anthropic, ""), Some("k"));
        assert_eq!(h, vec![("anthropic-version", "2026-10-21".to_string()), ("x-api-key", "k".to_string())]);
    }

    #[test]
    fn anthropic_events() {
        let start = r#"{"type":"message_start","message":{"usage":{"input_tokens":12,"cache_read_input_tokens":3,"output_tokens":1}}}"#;
        let (t, f, u, last) = read_all(Kind::Anthropic, &[
            start,
            r#"{"type":"content_block_start","index":0,"content_block":{"type":"thinking","thinking":"","signature":""}}"#,
            r#"{"type":"content_block_delta","index":0,"delta":{"type":"signature_delta","signature":"abc"}}"#,
            r#"{"type":"content_block_stop","index":0}"#,
            r#"{"type":"content_block_start","index":1,"content_block":{"type":"text","text":""}}"#,
            r#"{"type":"ping"}"#,
            r#"{"type":"content_block_delta","index":1,"delta":{"type":"text_delta","text":"Hel"}}"#,
            r#"{"type":"content_block_delta","index":1,"delta":{"type":"text_delta","text":"lo"}}"#,
            r#"{"type":"message_delta","delta":{"stop_reason":"end_turn"},"usage":{"output_tokens":42}}"#,
            r#"{"type":"message_stop"}"#,
        ]);
        assert_eq!((t.as_str(), f, u, last), ("Hello", Some(Finish::Done), Used { input: 15, output: 42 }, true));
        let end = |r: &str| read_all(Kind::Anthropic, &[r]).1.unwrap();
        assert_eq!(end(r#"{"type":"message_delta","delta":{"stop_reason":"max_tokens"}}"#), Finish::Cut);
        assert_eq!(end(r#"{"type":"message_delta","delta":{"stop_reason":"refusal","stop_details":{"explanation":"No."}}}"#), Finish::Refused("No.".into()));
        let p = read_piece(Kind::Anthropic, &json!({"type":"error","error":{"type":"overloaded_error","message":"Overloaded"}}), None);
        assert_eq!(p.error.as_deref(), Some("Overloaded."));
    }

    #[test]
    fn a_connection_that_breaks_off_is_an_error_not_a_short_answer() {
        let half = r#"{"choices":[{"delta":{"content":"delete(everything"},"finish_reason":null}]}"#;
        let m = serve(vec![Reply::Full(200, "text/event-stream", sse(&[half]))]);
        let (r, seen, _) = ask(&connection(Kind::Compatible, &m.url), None);
        assert_eq!(seen, "delete(everything");
        assert!(r.unwrap_err().contains("broke off"));
        let m = serve(vec![Reply::Full(200, "application/x-ndjson", "{\"message\":{\"content\":\"a\"},\"done\":false}\n".into())]);
        assert!(ask(&connection(Kind::Ollama, &m.url), None).0.unwrap_err().contains("broke off"));
    }

    #[test]
    fn a_complete_answer_without_a_reason_for_its_end_is_complete() {
        let m = serve(vec![Reply::Full(200, "text/event-stream", sse(&[r#"{"choices":[{"delta":{"content":"x = 1"}}]}"#]) + "data: [DONE]\n\n")]);
        let a = ask(&connection(Kind::Compatible, &m.url), None).0.unwrap();
        assert_eq!((a.text.as_str(), a.finish), ("x = 1", Finish::Done));
    }

    #[test]
    fn a_page_that_is_no_service_is_told_as_such() {
        for (kind, body) in [
            (Kind::Compatible, "<!doctype html>\n<html><body>Router</body></html>\n"), (Kind::Compatible, ""), (Kind::Compatible, "{\"hello\":1}"),
            (Kind::Ollama, "<!doctype html>\n<html></html>\n"),
        ] {
            let m = serve(vec![Reply::Full(200, "text/html", body.into())]);
            let e = ask(&connection(kind, &m.url), None).0.unwrap_err();
            assert!(e.contains("Check the address"), "{body}: {e}");
        }
    }

    #[test]
    fn errors_are_plain_and_never_hold_the_key() {
        let err = |code: u16, body: &str| {
            let m = serve(vec![Reply::Full(code, "application/json", body.into())]);
            ask(&connection(Kind::Compatible, &m.url), Some("sk-secret-1")).0.unwrap_err()
        };
        let e = err(401, r#"{"error":{"message":"Incorrect API key provided: sk-secret-1"}}"#);
        assert!(e.contains("did not accept the key") && e.contains("Incorrect API key provided: (key)") && !e.contains("sk-secret-1"), "{e}");
        // a long text is shortened; not even the start of the key may be left at its end
        for (code, body) in [
            (400, format!(r#"{{"error":{{"message":"{} sk-secret-1 is wrong"}}}}"#, "x".repeat(290))),
            (200, format!("data: {{\"error\":{{\"message\":\"{} sk-secret-1 is wrong\"}}}}\n\n", "x".repeat(290))),
            (400, format!("{} sk-secret-1", "x".repeat(290))),
        ] {
            let e = err(code, &body);
            assert!(e.contains("xxx") && !e.contains("sk-"), "{e}");
        }
        assert!(err(429, "{}").contains("limit or credit"));
        assert!(err(503, "<html><body>nginx</body></html>").ends_with("Try again in a moment."));
        assert!(err(302, "").contains("redirect"), "a redirect is not followed");
        let m = serve(vec![Reply::Full(200, "x", "{\"error\":\"out of memory\"}\n".into())]);
        assert!(ask(&connection(Kind::Ollama, &m.url), None).0.unwrap_err().contains("out of memory"));
    }

    /// Needs no network: `.invalid` never exists, and without a network the answer is the same.
    #[test]
    fn a_name_that_does_not_exist_is_told_as_such() {
        let to = connection(Kind::Compatible, "https://qu-studio-test.invalid/v1");
        let e = models(&to, None, Duration::from_secs(20)).unwrap_err();
        assert!(e.contains("no computer named qu-studio-test.invalid"), "{e}");
    }

    #[test]
    fn nothing_listening_says_what_to_start() {
        let free = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
        let e = ask(&connection(Kind::Ollama, &format!("http://{free}")), None).0.unwrap_err();
        assert!(e.contains("Ollama does not answer") && e.contains("Start it"), "{e}");
        let e = ask(&connection(Kind::Compatible, &format!("http://{free}")), None).0.unwrap_err();
        assert!(e.contains("Start Test service"), "{e}");
    }

    #[test]
    fn stop_ends_a_request_that_waits_for_its_first_word_and_closes_the_connection() {
        let m = serve(vec![Reply::Slow(vec![(20_000, "never".into())])]);
        let (to, stop) = (connection(Kind::Ollama, &m.url), Stop::default());
        let s2 = stop.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            s2.stop();
        });
        let t = Instant::now();
        let e = run(&call(&to, None, &hi()), &stop, &mut |_| ()).unwrap_err();
        assert!(e == STOPPED && t.elapsed() < Duration::from_secs(3), "{e} after {:?}", t.elapsed());
        std::thread::sleep(Duration::from_millis(300));
        assert!(*m.hung_up.lock().unwrap(), "the service must notice, or it goes on working");
        // stopped before it began: nothing is sent at all
        let m = serve(vec![Reply::Full(200, "x", String::new())]);
        assert_eq!(run(&call(&connection(Kind::Ollama, &m.url), None, &hi()), &stop, &mut |_| ()).unwrap_err(), STOPPED);
        assert!(m.asked.lock().unwrap().is_empty());
    }

    #[test]
    fn a_silent_service_is_given_up_after_the_time_limit() {
        let m = serve(vec![Reply::Slow(vec![(8_000, "late".into())])]);
        let mut to = connection(Kind::Ollama, &m.url);
        to.wait_seconds = Some(1);
        let t = Instant::now();
        let e = ask(&to, None).0.unwrap_err();
        assert!(e.contains("did not answer in time") && t.elapsed() < Duration::from_secs(5), "{e} after {:?}", t.elapsed());
    }

    #[test]
    fn reasoning_written_into_the_answer_is_left_out() {
        let through = |parts: &[&str]| {
            let mut r = Reasoning::default();
            let mut s: String = parts.iter().map(|p| r.pass(p)).collect();
            s += &r.rest();
            s
        };
        assert_eq!(through(&["\n<th", "ink>a < b", "</thi", "nk>\n\nx = 1", " <think>"]), "x = 1 <think>");
        assert_eq!(through(&["<", "3 is a heart"]), "<3 is a heart");
        assert_eq!(through(&["<thi"]), "<thi");
        assert_eq!(through(&["<think>never ends"]), "");
    }

    #[test]
    fn model_lists() {
        let m = serve(vec![Reply::Full(200, "application/json", r#"{"models":[
            {"name":"qwen2.5-coder:1.5b-base","size":986060385,"details":{"parameter_size":"1.5B","context_length":32768},"capabilities":["completion","insert"]},
            {"name":"qwen3.8:27b","size":17741872154,"details":{"parameter_size":"27.3B"},"capabilities":["completion","thinking"]}]}"#.into())]);
        let l = models(&connection(Kind::Ollama, &m.url), None, Duration::from_secs(5)).unwrap();
        assert_eq!((l[0].label.as_str(), l[0].context, l[0].fills, l[0].chats), ("1.5B, 1.0 GB", Some(32768), true, false));
        assert_eq!((l[1].fills, l[1].chats, l[1].thinks, &l[1].away), (false, true, true, &None));
        // Ollama on this PC also lists models that run elsewhere, under any name
        let m = serve(vec![Reply::Full(200, "application/json", r#"{"models":[
            {"name":"gpt-oss:120b-cloud","size":384,"details":{"parameter_size":"120B"}},
            {"name":"mine","remote_model":"gpt-oss:120b","remote_host":"https://ollama.com:443","size":384}]}"#.into())]);
        let l = models(&connection(Kind::Ollama, &m.url), None, Duration::from_secs(5)).unwrap();
        assert_eq!((l[0].away.as_deref(), l[1].away.as_deref()), (Some("ollama.com"), Some("ollama.com")));
        assert_eq!(l[0].label, "120B, runs at ollama.com, not on this PC");
        let m = serve(vec![Reply::Full(200, "application/json", r#"{"data":[{"id":"b","created":1},{"id":"a","created":2}]}"#.into())]);
        let l = models(&connection(Kind::Compatible, &m.url), None, Duration::from_secs(5)).unwrap();
        assert_eq!(l.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), ["a", "b"]);
        let m = serve(vec![Reply::Full(200, "text/html", "<html>a router</html>".into())]);
        assert!(models(&connection(Kind::Ollama, &m.url), None, Duration::from_secs(5)).unwrap_err().contains("not like Ollama"));
    }

    #[test]
    fn openai_models_that_cannot_chat_are_left_out() {
        for yes in ["gpt-6-luna", "o3-mini", "chatgpt-4o-latest"] { assert!(is_openai_chat(yes), "{yes}"); }
        for no in ["gpt-4o-realtime", "whisper-1", "text-embedding-3", "omni-moderation", "gpt-image-1", "o", ""] { assert!(!is_openai_chat(no), "{no}"); }
    }
}
