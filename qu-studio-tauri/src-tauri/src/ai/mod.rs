//! AI in Qu Studio: optional, off by default.
//!
//! Every request goes through [`Ai::ask`]. In this order: the master switch, a
//! chosen service and model, the daily limit, the key, the user's yes for a
//! service that is not on this PC, and only then a connection. The answer comes
//! back in pieces as `ai` events; nothing is ever put into a file from here.
//!
//! - `settings.rs` which services there are
//! - `keys.rs` where their keys are
//! - `prompts.rs` what is asked
//! - `grounding.rs` which functions of Qu the model is told about
//! - `review.rs` which findings of a review are shown
//! - `faster.rs` whether a faster version of a script is one
//! - `wire.rs` how it is sent and read
//! - `typing.rs` what of a suggestion is shown

pub mod faster;
pub mod grounding;
pub mod keys;
pub mod prompts;
pub mod review;
pub mod settings;
pub mod typing;
pub mod wire;

use keys::{Keys, SystemKeys};
use prompts::{user, Task};
use serde::{Deserialize, Serialize};
use settings::{Connection, Kind, Settings};
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::Manager;
use wire::{Finish, Model, Progress, Stop, Turn, Used};

pub const OFF: &str = "AI is off - turn it on in Settings";
const USE_FILE: &str = "ai_usage.json";
/// Sent requests that stay readable in this session. Suggestions come by the
/// dozen and must not push the others out.
const REMEMBER: usize = 50;
const REMEMBER_SUGGESTIONS: usize = 10;

/// How often a model may correct what Qu finds wrong with its code.
const ROUNDS: usize = 2;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Request {
    /// Chosen by the page; the events and `ai_stop` name it.
    pub id: String,
    #[serde(flatten)]
    pub task: Task,
    /// The user's calendar day, `2026-12-30`: the limit is per day where they are.
    pub day: String,
    /// The user has seen what goes to this service and said yes, for this session.
    #[serde(default)]
    pub allow: bool,
}

/// One request as it was sent, or as it would be.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Sent {
    pub id: String,
    pub at: u64,
    pub task: &'static str,
    /// 0, or which correction of the first answer this asks for.
    pub correction: usize,
    pub service: String,
    pub host: String,
    pub url: String,
    pub model: String,
    pub local: bool,
    /// The body exactly as it goes out.
    pub body: serde_json::Value,
    pub left_out: usize,
    pub used: Option<Used>,
}

#[derive(Debug, Serialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum Reply {
    /// The answer follows in events.
    Started { service: String, model: String, local: bool },
    /// First request to this service in this session: show this, then ask again
    /// with `allow`.
    Confirm { sending: Box<Sent> },
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "event", rename_all = "camelCase")]
pub enum Event {
    Text { id: String, text: String },
    Thinking { id: String },
    /// The answer is there; Qu runs the old and the new version.
    Comparing { id: String },
    /// Qu found something wrong with the code; the model writes it again.
    Again { id: String, round: usize, of: usize, problems: Vec<String> },
    #[serde(rename_all = "camelCase")]
    End { id: String, text: String, note: Option<String>, used: Option<Used>, service: String, model: String },
    Failed { id: String, error: String, stopped: bool },
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Day {
    day: String,
    tokens: u64,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Tally {
    pub requests: u64,
    pub input: u64,
    pub output: u64,
    /// Some service did not report its count; the numbers hold estimates.
    pub estimated: bool,
}

#[derive(Default)]
struct Session {
    running: HashMap<String, Stop>,
    /// Services the user agreed to, by address.
    allowed: HashSet<String>,
    /// What the user is being asked about: only this may be sent on a yes.
    shown: HashMap<String, (String, serde_json::Value)>,
    sent: VecDeque<Sent>,
    tally: BTreeMap<String, Tally>,
    /// Ollama: the models of an address, and the context a model was started
    /// with. A different context makes Ollama load the model again.
    models: HashMap<String, Vec<Model>>,
    contexts: HashMap<String, u32>,
}

pub struct Ai {
    dir: PathBuf,
    keys: Box<dyn Keys>,
    env: Box<dyn Fn(&str) -> Option<String> + Send + Sync>,
    qu: Box<dyn typing::Language>,
    session: Mutex<Session>,
    /// One writer at a time for the settings and the usage file.
    files: Mutex<()>,
    /// What went wrong when the settings of an older Studio were taken over.
    old_problem: Option<String>,
}

type Emit = Arc<dyn Fn(Event) + Send + Sync>;

impl Ai {
    pub fn new(dir: PathBuf, keys: Box<dyn Keys>, qu: Box<dyn typing::Language>) -> Ai {
        let old_problem = settings::take_over_old(&dir, keys.as_ref());
        Ai { dir, keys, env: Box::new(|n| std::env::var(n).ok()), qu, session: Mutex::default(), files: Mutex::default(), old_problem }
    }

    fn change(&self, f: impl FnOnce(&mut Settings) -> Result<(), String>) -> Result<Settings, String> {
        let _one = self.files.lock().unwrap();
        let mut s = Settings::load_to_change(&self.dir)?;
        f(&mut s)?;
        s.save(&self.dir)?;
        Ok(s)
    }

    fn on(&self) -> Result<Settings, String> {
        let s = Settings::load(&self.dir);
        if s.enabled { Ok(s) } else { Err(OFF.into()) }
    }

    fn key(&self, c: &Connection) -> Result<Option<String>, String> {
        let saved = if c.key_saved { self.keys.get(&c.key_name())? } else { None };
        let key = saved.or_else(|| if c.key_env().is_empty() { None } else { (self.env)(c.key_env()) });
        let key = key.map(|k| k.trim().to_string()).filter(|k| !k.is_empty());
        if let Some(k) = &key {
            keys::check(k).map_err(|e| format!("{}: {e}", c.name))?;
            c.may_send_key()?;
        } else if c.needs_key() {
            return Err(format!("There is no key for {} yet. Enter it in the AI settings, or set {} before you start Qu Studio.", c.name, c.key_env()));
        }
        Ok(key)
    }

    fn day(&self) -> Day {
        std::fs::read_to_string(self.dir.join(USE_FILE)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }

    fn used_on(&self, day: &str) -> u64 {
        let d = self.day();
        if d.day == day { d.tokens } else { 0 }
    }

    /// The models of an Ollama, asked once per session and address, and again
    /// when `name` is not among them (it may have been pulled meanwhile).
    fn ollama(&self, c: &Connection, name: &str) -> Result<Model, String> {
        let find = |l: &[Model]| l.iter().find(|m| m.id == name || m.id == format!("{name}:latest")).cloned();
        if let Some(m) = self.session.lock().unwrap().models.get(c.base()).and_then(|l| find(l)) {
            return Ok(m);
        }
        let list = wire::models(c, None, Duration::from_secs(10))?;
        let m = find(&list);
        self.session.lock().unwrap().models.insert(c.base().to_string(), list);
        m.ok_or_else(|| format!("Ollama has no model named {name}. Choose another in the AI settings, or run: ollama pull {name}"))
    }

    pub fn ask(self: &Arc<Self>, mut r: Request, emit: Emit) -> Result<Reply, String> {
        let s = self.on()?;
        if let Task::Review { file, found, about } = &mut r.task {
            *found = self.qu.check(file, about.path.as_deref()).unwrap_or_default();
        }
        let c = s.get(&s.active).ok_or("No AI service is chosen yet. Open the AI settings and add one.")?.clone();
        let typing = r.task.typing();
        let model = if typing { &c.typing_model } else { &c.chat_model }.trim().to_string();
        if model.is_empty() {
            return Err(format!("Choose a model {} for {} in the AI settings.", if typing { "for suggestions" } else { "for questions" }, c.name));
        }
        if matches!(r.task, Task::Complete { auto: true, .. }) && !c.suggests() {
            return Err(format!("Suggestions while typing are off for {}.", c.name));
        }
        // An Ollama on this PC hands the text for its cloud models on to another
        // computer. It knows which these are, whatever they are named.
        let mut ollama = if c.kind == Kind::Ollama && c.local() { Some(self.ollama(&c, &model)?) } else { None };
        let away = ollama.as_ref().and_then(|m| m.away.clone());
        let local = c.local() && away.is_none();
        if let (false, Some(limit)) = (local, s.daily_limit) {
            let used = self.used_on(&r.day);
            if used >= limit {
                return Err(format!("The daily limit of {limit} tokens is reached ({used} used today). Change it in the AI settings, or use a model on this PC."));
            }
        }
        let key = self.key(&c)?;

        let functions = self.functions(&r.task);
        let p = prompts::prompt(&r.task, &functions);
        let mut input = size(&p.system, &p.turns);
        let longest = match &r.task {
            // Elsewhere a model may think first, and that counts too.
            Task::Complete { before, after, .. } => match (local, typing::several_lines(before, after)) {
                (false, _) => 2000,
                (true, false) => 64,
                (true, true) => 200,
            },
            _ => c.longest_answer.filter(|n| *n > 0).unwrap_or(match (local, r.task.needs_thought()) {
                (true, false) => 4096,
                (true, true) => 8192,
                _ => 16_000,
            }),
        };

        let (mut context, mut think, mut fill, mut until) = (0, None, None, "");
        if c.kind == Kind::Ollama {
            let m = match ollama.take() {
                Some(m) => m,
                None => self.ollama(&c, &model)?,
            };
            if m.thinks {
                think = Some((c.think || r.task.needs_thought()) && !typing);
            }
            if let (Task::Complete { before, after, .. }, true) = (&r.task, m.fills) {
                let (near, rest) = prompts::around(before, after);
                fill = Some((format!("{functions}{near}"), rest.to_string()));
                until = if typing::several_lines(before, after) { "\n\n" } else { "\n" };
            }
            context = self.context(&c, &m, input, longest).map_err(|e| match &r.task {
                Task::Chat { turns, .. } if turns.len() > 1 => format!("{e} Or start a new conversation: the earlier turns are sent with every question."),
                _ => e,
            })?;
            ollama = Some(m);
        }

        let call = wire::Call {
            to: &c, key: key.as_deref(), model: &model, system: &p.system, turns: &p.turns,
            fill: fill.as_ref().map(|(a, b)| (a.as_str(), b.as_str())), until, longest, context, think,
        };
        let (url, body) = wire::request(&call);
        // A yes is for one address: another one, or the same without https, is asked about again.
        let place = format!("{}@{}{}", c.id, c.base(), away.as_ref().map_or(String::new(), |h| format!(" {h}")));
        let sending = Sent {
            id: r.id.clone(), at: now(), task: r.task.name(), correction: 0, service: c.name.clone(), host: away.unwrap_or_else(|| c.host()), url,
            model: model.clone(), local, body, left_out: p.left_out, used: None,
        };

        let stop = Stop::default();
        {
            let mut n = self.session.lock().unwrap();
            if !local && !n.allowed.contains(&place) {
                // The yes counts for the text that was shown. When something has
                // changed since then, the user sees the new text first.
                let seen = n.shown.remove(&r.id).is_some_and(|(url, body)| url == sending.url && body == sending.body);
                if !(r.allow && seen) {
                    if n.shown.len() > 8 {
                        n.shown.clear(); // questions that were answered with no
                    }
                    n.shown.insert(r.id.clone(), (sending.url.clone(), sending.body.clone()));
                    return Ok(Reply::Confirm { sending: Box::new(sending) });
                }
                n.allowed.insert(place);
            }
            if n.running.contains_key(&r.id) {
                return Err("This request is already running.".into());
            }
            n.running.insert(r.id.clone(), stop.clone());
        }
        // Reading a key or asking Ollama can take a while. AI may have been turned
        // off since the start; from here on, turning it off stops this request.
        if let Err(off) = self.on() {
            self.session.lock().unwrap().running.remove(&r.id);
            return Err(off);
        }
        self.remember(sending.clone());
        let started = Reply::Started { service: c.name.clone(), model: model.clone(), local };

        let me = self.clone();
        std::thread::spawn(move || {
            let id = r.id.clone();
            let mut turns = p.turns;
            // The script as corrected so far, and the best answer up to now.
            let mut file = if let Task::Fix { file, .. } = &r.task { file.clone() } else { String::new() };
            let mut best: Option<(String, Vec<String>)> = None;
            let mut round = 0;
            let work = || loop {
                let call = wire::Call {
                    to: &c, key: key.as_deref(), model: &model, system: &p.system, turns: &turns,
                    fill: fill.as_ref().map(|(a, b)| (a.as_str(), b.as_str())), until, longest, context, think,
                };
                let (done, got, waiting) = stream(&call, &stop, &id, &emit);
                let used = done.as_ref().ok().and_then(|a| a.used);
                // A request that was stopped or broke off was still paid for, also
                // when the model was only thinking so far.
                if let (Ok(_), _) | (_, Some(_)) = (&done, got) {
                    me.count(&c, local, &r.day, used, Used { input: input as u64, output: got.unwrap_or(0) as u64 }, &id);
                }
                let mut notes = me.notes(&done, &r.task, &c, input, longest, p.left_out);
                let answer = match usable(done, &r.task, &model, longest) {
                    Ok(a) => a,
                    Err(_) if stop.stopped() => {
                        if !waiting.is_empty() {
                            emit(Event::Text { id: id.clone(), text: waiting });
                        }
                        break Event::Failed { id: id.clone(), error: "Stopped.".into(), stopped: true };
                    }
                    // The answer before this one is still there.
                    Err(e) => match best {
                        Some((text, problems)) => {
                            notes.push(still_wrong(&problems));
                            notes.push(format!("It could not be corrected: {e}"));
                            break me.end(&id, text, notes, used, &c, &model);
                        }
                        None => {
                            if !waiting.is_empty() {
                                emit(Event::Text { id: id.clone(), text: waiting });
                            }
                            break Event::Failed { id: id.clone(), error: e, stopped: false };
                        }
                    },
                };
                let (text, problems, next) = me.judge(&r.task, &file, &answer, &stop, &|| emit(Event::Comparing { id: id.clone() }));
                if stop.stopped() {
                    break Event::Failed { id: id.clone(), error: wire::STOPPED.into(), stopped: true };
                }
                if let Some(t) = &text {
                    if matches!(r.task, Task::Fix { .. }) {
                        file = t.clone();
                    }
                    if best.as_ref().map_or(true, |(_, old)| problems.len() <= old.len()) {
                        best = Some((t.clone(), problems.clone()));
                    }
                }
                if let (Some(next), true) = (next, round < ROUNDS) {
                    turns.push(Turn { role: "assistant".into(), text: answer });
                    turns.push(user(next));
                    input = size(&p.system, &turns);
                    let fits = ollama.as_ref().map_or(Ok(0), |m| me.context(&c, m, input, longest));
                    let paid = local || s.daily_limit.map_or(true, |l| me.used_on(&r.day) < l);
                    if let (Ok(room), true, false) = (fits, paid, stop.stopped()) {
                        context = room;
                        round += 1;
                        let call = wire::Call {
                            to: &c, key: key.as_deref(), model: &model, system: &p.system, turns: &turns, fill: None, until, longest, context, think,
                        };
                        me.remember(Sent { at: now(), body: wire::request(&call).1, correction: round, ..sending.clone() });
                        emit(Event::Again { id: id.clone(), round, of: ROUNDS, problems });
                        continue;
                    }
                }
                break match best {
                    None => Event::Failed { id: id.clone(), error: problems.join(" "), stopped: false },
                    Some((text, problems)) => {
                        if !problems.is_empty() {
                            notes.push(still_wrong(&problems));
                        }
                        me.end(&id, text, notes, used, &c, &model)
                    }
                };
            };
            // Whatever an answer holds, the page hears an end and does not wait for ever.
            let ended = std::panic::catch_unwind(std::panic::AssertUnwindSafe(work)).unwrap_or_else(|_| Event::Failed {
                id: id.clone(), error: "Qu Studio could not work with this answer. Ask again, or try another model.".into(), stopped: false,
            });
            me.session.lock().unwrap_or_else(|e| e.into_inner()).running.remove(&id);
            emit(ended);
        });
        Ok(started)
    }

    fn remember(&self, sent: Sent) {
        let mut n = self.session.lock().unwrap();
        n.sent.push_front(sent);
        let (mut suggestions, mut others) = (0, 0);
        n.sent.retain(|s| {
            let (count, most) = if s.task == "Suggestion" { (&mut suggestions, REMEMBER_SUGGESTIONS) } else { (&mut others, REMEMBER) };
            *count += 1;
            *count <= most
        });
    }

    /// The functions of Qu a model is told about for this task.
    fn functions(&self, task: &Task) -> String {
        let find = |ask: &str, file: &str| grounding::functions_for(ask, file, &self.qu.functions());
        match task {
            Task::Complete { before, about, .. } if !about.prose => typing::functions_near(before, &self.qu.functions()),
            Task::Chat { turns, file, selection, error, .. } => {
                let asked = turns.last().map_or("", |t| t.text.as_str());
                find(&format!("{asked} {error}"), if selection.trim().is_empty() { file } else { selection })
            }
            Task::Fix { file, error, .. } => find(error, file),
            Task::Review { file, .. } => find("", file),
            // what a loop is most often replaced with
            Task::Optimise { file, .. } => find("cumsum cumprod diff sort argsort argmin outer conv unique pmap", file),
            Task::Write { instruction, before, about, .. } if !about.prose => find(instruction, before),
            Task::Change { instruction, selection, about, .. } if !about.prose => find(instruction, selection),
            _ => String::new(),
        }
    }

    /// The text an answer stands for, what is wrong with it, and what to tell
    /// the model so that it writes it again (`None`: nothing). `comparing` is
    /// called before the scripts are run, which can take a while.
    fn judge(&self, task: &Task, file: &str, answer: &str, stop: &Stop, comparing: &dyn Fn()) -> (Option<String>, Vec<String>, Option<String>) {
        let wrong = |before: &str, new: &str, after: &str, old: Option<&str>, about: &prompts::About| -> (Vec<String>, String) {
            let Some(found) = typing::brought(self.qu.as_ref(), before, new, after, old, about) else {
                return (vec![], String::new());
            };
            let whole = format!("{before}{new}{after}");
            let lines: Vec<&str> = whole.lines().collect();
            let told: Vec<String> = found.iter().map(|p| format!("line {}: {}", p.line + 1, p.message)).collect();
            // The model does not see line numbers: it is shown the line itself.
            let shown = found.iter().map(|p| format!("- in `{}`: {}\n", lines.get(p.line).map_or("", |l| l.trim()), p.message)).collect();
            (told, shown)
        };
        const CORRECT: &str = "Correct it. Answer in the same form as before, with the complete new text and nothing else.";
        match task {
            Task::Fix { about, .. } => match prompts::replaced(file, answer) {
                Err(e) => (None, vec![e], Some("Your answer was not in the form that was asked for: <replace lines=\"12-13\"> blocks with line numbers of the file, and nothing else. Answer again in this form.".into())),
                Ok(new) => {
                    let (told, _) = wrong("", &new, "", None, about);
                    let next = (!told.is_empty()).then(|| format!(
                        "The file is now:\n<file>\n{}\n</file>\n\nQu still finds:\n{}\n\nCorrect it with <replace> blocks for this file, in the same form as before.",
                        prompts::numbered(&new), told.iter().map(|t| format!("- {t}")).collect::<Vec<_>>().join("\n")));
                    (Some(new), told, next)
                }
            },
            Task::Write { about, .. } if about.prose => (Some(answer.trim_matches(['\n', '\r']).to_string()), vec![], None),
            Task::Change { selection, before, about, .. } if about.prose => (Some(prompts::like_selection(before, selection, answer)), vec![], None),
            Task::Change { selection, before, only_comments: true, .. } => {
                let new = prompts::like_selection(before, selection, &prompts::code_of(answer));
                if prompts::same_code(selection, &new) {
                    return (Some(new), vec![], None);
                }
                (None, vec!["The model changed the code and not only its comments, so nothing is offered. Ask again, or try another model.".into()],
                    Some("You changed the code itself. Only comments may be added or changed; every statement stays exactly as it is. Answer again with the complete selection.".into()))
            }
            Task::Write { before, after, about, .. } => {
                let new = prompts::code_of(answer);
                let (told, shown) = wrong(before, &new, after, Some(""), about);
                let next = (!told.is_empty()).then(|| format!("Qu finds in your code:\n{shown}\n{CORRECT}"));
                (Some(new), told, next)
            }
            Task::Change { selection, before, after, about, .. } => {
                let new = prompts::like_selection(before, selection, &prompts::code_of(answer));
                let (told, shown) = wrong(before, &new, after, Some(selection), about);
                let next = (!told.is_empty()).then(|| format!("Qu finds in your code:\n{shown}\n{CORRECT}"));
                (Some(new), told, next)
            }
            Task::Complete { before, after, about, .. } => {
                let text = typing::shape(before, answer, after);
                let good = text.is_empty() || about.prose || typing::fits(self.qu.as_ref(), before, &text, after, about.path.as_deref(), &about.session);
                (Some(if good { text } else { String::new() }), vec![], None)
            }
            Task::Review { file, found, about } => match review::read(self.qu.as_ref(), file, found, answer, about) {
                Some(r) => (Some(serde_json::to_string(&r).unwrap_or_default()), vec![], None),
                None => (None, vec!["The model did not answer in the form it was asked for, so there is no review. Ask again, or try another model.".into()],
                    Some("Your answer was not in the form that was asked for: <finding> blocks with <code> and <why>, or <nothing/>, and nothing else. Answer again in this form.".into())),
            },
            Task::Optimise { file, seconds, memory, about, .. } => {
                const AGAIN: &str = "The file is still the original. Answer again with <replace> blocks for it, with the line numbers of the first message, and nothing else.";
                let no_way = || (None, vec!["The model sees no way to make this script clearly faster.".into()], None);
                if answer.trim() == faster::NOTHING {
                    return no_way();
                }
                let new = match prompts::replaced(file, answer) {
                    Ok(new) if new == *file => return no_way(),
                    Ok(new) => new,
                    Err(e) => return (None, vec![e], Some(format!("Your answer was not in the form that was asked for: <replace lines=\"12-13\"> blocks with line numbers of the file. {AGAIN}"))),
                };
                let (told, shown) = wrong("", &new, "", Some(file.as_str()), about);
                if !told.is_empty() {
                    let told = format!("Qu finds a mistake in the model's version, so it is not offered: {}.", in_words(&told));
                    return (None, vec![told], Some(format!("Qu finds in your version:\n{shown}\n{AGAIN}")));
                }
                comparing();
                match faster::compare(self.qu.as_ref(), file, &new, (*seconds, *memory), about.path.as_deref(), stop) {
                    Ok(faster::Outcome::Offer(f)) => (Some(serde_json::to_string(&f).unwrap_or_default()), vec![], None),
                    Ok(faster::Outcome::Not(why, next)) => (None, vec![why], next.map(|n| format!("{n} {AGAIN}"))),
                    Err(e) => (None, vec![e], None),
                }
            }
            Task::Chat { .. } => (Some(answer.to_string()), vec![], None),
        }
    }

    /// How long a script takes and where, before a model is asked to make it
    /// faster. `ai_stop` with this id ends it.
    pub fn measure(&self, id: &str, file: &str, path: Option<&str>) -> Result<faster::Measured, String> {
        self.on()?;
        let stop = Stop::default();
        self.session.lock().unwrap().running.insert(id.to_string(), stop.clone());
        let done = faster::measure(self.qu.as_ref(), file, path, &stop);
        self.session.lock().unwrap().running.remove(id);
        done
    }

    /// Something to know about an answer.
    fn notes(&self, done: &Result<wire::Answer, String>, task: &Task, c: &Connection, input: u32, longest: u32, left_out: usize) -> Vec<String> {
        let mut notes = vec![];
        let Ok(a) = done else { return notes };
        if a.finish == Finish::Cut && !task.typing() {
            notes.push(format!("The answer was cut off after {longest} tokens."));
        }
        if left_out > 0 {
            notes.push(format!("The file is long: {left_out} lines of it were not sent."));
        }
        // Some servers drop the start of a long text without a word.
        if let Some(u) = a.used.filter(|u| u.input > 0 && c.kind == Kind::Compatible) {
            if input > 2000 && u.input < input as u64 / 4 {
                notes.push(format!("{} read only {} tokens of about {input}: the text was too long for the model, so the answer may miss something.", c.name, u.input));
            }
        }
        // Code in an answer to a question: what Qu does not know in it. Names
        // may be meant for the user to fill in, functions cannot.
        if let Task::Chat { file, path, .. } = task {
            let about = prompts::About { path: path.clone(), ..Default::default() };
            let mut unknown: Vec<String> = vec![];
            for code in prompts::blocks(&a.text) {
                let found = typing::brought(self.qu.as_ref(), &format!("{file}\n"), &code, "", Some(""), &about).unwrap_or_default();
                for p in found.into_iter().filter(|p| matches!(p.kind.as_str(), "unknown-function" | "unknown-option")) {
                    if !unknown.contains(&p.message) {
                        unknown.push(p.message);
                    }
                }
            }
            if !unknown.is_empty() {
                notes.push(format!("Not everything in this code exists in Qu: {}.", in_words(&unknown)));
            }
        }
        notes
    }

    fn end(&self, id: &str, text: String, notes: Vec<String>, used: Option<Used>, c: &Connection, model: &str) -> Event {
        Event::End { id: id.to_string(), text, note: (!notes.is_empty()).then(|| notes.join(" ")), used, service: c.name.clone(), model: model.to_string() }
    }

    /// How much an Ollama model may read and write together. It is told so with
    /// every request, because its own default is small. A larger one costs
    /// memory and a new load, so it grows in steps and does not shrink again.
    fn context(&self, c: &Connection, m: &Model, input: u32, longest: u32) -> Result<u32, String> {
        let most = c.context.filter(|n| *n > 0).or(m.context).unwrap_or(8192);
        let need = input + longest.min(most / 2);
        if input + 200 > most {
            return Err(format!("This is too long for {}: about {input} tokens, and it reads {most}. Select a smaller part, or choose another model.", m.id));
        }
        let mut n = self.session.lock().unwrap();
        let have = n.contexts.entry(format!("{} {}", c.base(), m.id)).or_insert(0);
        *have = need.max(8192).next_power_of_two().max(*have).min(most);
        Ok(*have)
    }

    fn count(&self, c: &Connection, local: bool, day: &str, used: Option<Used>, guess: Used, id: &str) {
        let u = used.unwrap_or(guess);
        {
            let mut n = self.session.lock().unwrap();
            let t = n.tally.entry(c.name.clone()).or_default();
            t.requests += 1;
            t.input += u.input;
            t.output += u.output;
            t.estimated |= used.is_none();
            if let Some(s) = n.sent.iter_mut().find(|s| s.id == id) {
                s.used = Some(u);
            }
        }
        if !local {
            let _one = self.files.lock().unwrap();
            let d = Day { day: day.to_string(), tokens: self.used_on(day) + u.input + u.output };
            let _ = std::fs::create_dir_all(&self.dir);
            let _ = std::fs::write(self.dir.join(USE_FILE), serde_json::to_string(&d).unwrap_or_default());
        }
    }

    pub fn stop(&self, id: &str) {
        let s = self.session.lock().unwrap().running.get(id).cloned();
        if let Some(s) = s {
            s.stop();
        }
    }

    pub fn stop_all(&self) {
        let all: Vec<Stop> = self.session.lock().unwrap().running.values().cloned().collect();
        all.iter().for_each(Stop::stop);
    }
}

/// Sends a request and hands on the answer piece by piece. Also returns about
/// how many tokens of text arrived (`None`: nothing at all, not even a thought),
/// and the piece that was not handed on yet.
fn stream(call: &wire::Call, stop: &Stop, id: &str, emit: &Emit) -> (Result<wire::Answer, String>, Option<u32>, String) {
    // Pieces are gathered for a moment: a fast model would otherwise send the
    // page hundreds of messages a second.
    let (mut waiting, mut last, mut thought) = (String::new(), Instant::now(), false);
    let mut got = 0u32;
    let done = wire::run(call, stop, &mut |p| match p {
        Progress::Text(t) => {
            got += prompts::tokens(t);
            waiting.push_str(t);
            if last.elapsed() > Duration::from_millis(40) {
                emit(Event::Text { id: id.to_string(), text: std::mem::take(&mut waiting) });
                last = Instant::now();
            }
        }
        Progress::Thinking if !thought => {
            thought = true;
            emit(Event::Thinking { id: id.to_string() });
        }
        Progress::Thinking => {}
    });
    (done, (got > 0 || thought).then_some(got), waiting)
}

/// The text of an answer that can be used, or why there is none.
fn usable(done: Result<wire::Answer, String>, task: &Task, model: &str, longest: u32) -> Result<String, String> {
    let a = done?;
    if let Finish::Refused(why) = &a.finish {
        return Err(format!("{model} declined to answer.{}{}", if why.is_empty() { "" } else { " " }, why));
    }
    let cut = a.finish == Finish::Cut;
    if cut && task.is_code() && !task.typing() {
        return Err(format!("The answer is longer than {longest} tokens and was cut off, so it is not offered. Raise \"Longest answer\" in the AI settings (More options), or ask for less."));
    }
    if a.text.trim().is_empty() && !task.typing() {
        return Err(if cut {
            format!("{model} used all {longest} tokens for thinking and gave no answer. Raise \"Longest answer\" in the AI settings (More options).")
        } else {
            format!("{model} gave an empty answer.")
        });
    }
    Ok(a.text)
}

fn still_wrong(problems: &[String]) -> String {
    let more = problems.len().saturating_sub(3);
    format!("Qu still finds a mistake in it: {}{}.", in_words(&problems[..problems.len() - more]), if more > 0 { format!("; and {more} more") } else { String::new() })
}

/// Qu's messages inside a sentence: without Markdown, the hint in brackets.
fn in_words(problems: &[String]) -> String {
    let one = |p: &String| match p.replace('`', "").split_once(" -- did you mean ") {
        Some((what, hint)) => format!("{what} (did you mean {hint})"),
        None => p.replace('`', ""),
    };
    problems.iter().map(one).collect::<Vec<_>>().join("; ")
}

fn size(system: &str, turns: &[Turn]) -> u32 {
    prompts::tokens(system) + turns.iter().map(|t| prompts::tokens(&t.text) + 8).sum::<u32>()
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

// ---- What the page sees ----

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Shown {
    #[serde(flatten)]
    connection: Connection,
    host: String,
    local: bool,
    /// Suggests while typing, chosen or by default.
    suggests: bool,
    /// `saved`, `environment` or `none`. Never the key itself.
    key: &'static str,
    /// The variable a key would be read from.
    key_variable: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Public {
    enabled: bool,
    active: String,
    connections: Vec<Shown>,
    daily_limit: Option<u64>,
    key_store: &'static str,
    problem: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Found {
    kind: Kind,
    name: String,
    url: String,
    models: Vec<Model>,
    chat_model: String,
    typing_model: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Record {
    sent: Vec<Sent>,
    tally: BTreeMap<String, Tally>,
    today: u64,
}

impl Ai {
    fn shown(&self, c: &Connection) -> Shown {
        let from_env = !c.key_env().is_empty() && (self.env)(c.key_env()).is_some_and(|k| !k.trim().is_empty());
        // For a cloud model of an Ollama: where the text really goes.
        let away = if c.kind == Kind::Ollama && c.local() {
            let known = self.session.lock().unwrap().models.get(c.base()).and_then(|l| l.iter().find(|m| m.id == c.chat_model.trim())).and_then(|m| m.away.clone());
            known.or_else(|| wire::away(&c.chat_model, None))
        } else {
            None
        };
        Shown {
            local: c.local() && away.is_none(), host: away.unwrap_or_else(|| c.host()), suggests: c.suggests(), key_variable: c.key_env().to_string(),
            key: if c.key_saved { "saved" } else if from_env { "environment" } else { "none" },
            connection: c.clone(),
        }
    }

    pub fn public(&self) -> Public {
        self.show(Settings::load(&self.dir))
    }

    fn show(&self, s: Settings) -> Public {
        Public {
            enabled: s.enabled, active: s.active.clone(), connections: s.connections.iter().map(|c| self.shown(c)).collect(),
            daily_limit: s.daily_limit, key_store: keys::STORE, problem: self.old_problem.clone(),
        }
    }

    pub fn set_enabled(&self, on: bool) -> Result<Public, String> {
        let saved = self.change(|s| { s.enabled = on; Ok(()) });
        // After the switch is saved: a request that starts just now either sees
        // the switch or is stopped here.
        if !on {
            self.stop_all();
        }
        Ok(self.show(saved?))
    }

    /// Adds or changes a service. `key`: `None` keeps what is saved, `""` removes it.
    pub fn save(&self, mut c: Connection, key: Option<String>) -> Result<Public, String> {
        c.url = c.url.trim().trim_end_matches('/').to_string();
        c.name = c.name.trim().to_string();
        c.check()?;
        let key = key.map(|k| k.trim().to_string());
        let before = Settings::load(&self.dir).get(&c.id).cloned();
        c.key_saved = before.as_ref().is_some_and(|b| b.key_saved && b.key_name() == c.key_name());
        if let Some(k) = &key {
            if k.is_empty() {
                self.keys.remove(&c.key_name())?;
                c.key_saved = false;
            } else {
                keys::check(k)?;
                c.may_send_key()?;
                self.keys.set(&c.key_name(), k)?;
                c.key_saved = true;
            }
        }
        // A new address needs its key entered again; the old one is not left behind.
        if let Some(b) = before.filter(|b| b.key_saved && b.key_name() != c.key_name()) {
            let _ = self.keys.remove(&b.key_name());
        }
        Ok(self.show(self.change(|s| {
            if s.active.is_empty() || s.get(&s.active).is_none() {
                s.active = c.id.clone();
            }
            match s.connections.iter_mut().find(|x| x.id == c.id) {
                Some(x) => *x = c,
                None => s.connections.push(c),
            }
            Ok(())
        })?))
    }

    pub fn remove(&self, id: &str) -> Result<Public, String> {
        if let Some(c) = Settings::load(&self.dir).get(id).filter(|c| c.key_saved) {
            self.keys.remove(&c.key_name())?;
        }
        Ok(self.show(self.change(|s| {
            s.connections.retain(|c| c.id != id);
            if s.active == id {
                s.active = s.connections.first().map(|c| c.id.clone()).unwrap_or_default();
            }
            Ok(())
        })?))
    }

    pub fn choose(&self, id: &str) -> Result<Public, String> {
        Ok(self.show(self.change(|s| {
            if s.get(id).is_none() {
                return Err("This service is not in the list any more.".into());
            }
            s.active = id.to_string();
            Ok(())
        })?))
    }

    pub fn set_limit(&self, limit: Option<u64>) -> Result<Public, String> {
        Ok(self.show(self.change(|s| { s.daily_limit = limit; Ok(()) })?))
    }

    /// The models of a service that may not be saved yet. Also the connection
    /// test: it needs the address and the key to be right, and costs nothing.
    pub fn models(&self, c: &Connection, typed_key: Option<String>) -> Result<Vec<Model>, String> {
        self.on()?;
        c.check()?;
        let typed = typed_key.map(|k| k.trim().to_string()).filter(|k| !k.is_empty());
        let key = if let Some(k) = typed {
            keys::check(&k)?;
            c.may_send_key()?;
            Some(k)
        } else {
            let saved = Settings::load(&self.dir).get(&c.id).is_some_and(|b| b.key_saved && b.key_name() == c.key_name());
            self.key(&Connection { key_saved: saved, ..c.clone() })?
        };
        let list = wire::models(c, key.as_deref(), Duration::from_secs(15))?;
        if c.kind == Kind::Ollama {
            self.session.lock().unwrap().models.insert(c.base().to_string(), list.clone());
        }
        Ok(list)
    }

    /// Looks for services that run on this PC, at their usual addresses only.
    pub fn find(&self) -> Result<Vec<Found>, String> {
        self.on()?;
        let ollama = ollama_address((self.env)("OLLAMA_HOST").as_deref());
        let places = [(Kind::Ollama, "Ollama", ollama), (Kind::Compatible, "LM Studio", "http://127.0.0.1:1234/v1".to_string())];
        let asked: Vec<_> = places.into_iter().map(|(kind, name, url)| std::thread::spawn(move || find_at(kind, name, url))).collect();
        Ok(asked.into_iter().filter_map(|t| t.join().ok().flatten()).collect())
    }

    pub fn record(&self, day: &str) -> Record {
        let n = self.session.lock().unwrap();
        Record { sent: n.sent.iter().cloned().collect(), tally: n.tally.clone(), today: self.used_on(day) }
    }
}

/// Where Ollama listens: `OLLAMA_HOST` when it names this PC, else the default.
fn ollama_address(host: Option<&str>) -> String {
    const USUAL: &str = "http://127.0.0.1:11434";
    let h = host.unwrap_or("").trim().trim_end_matches('/');
    if h.is_empty() {
        return USUAL.into();
    }
    let bare = !h.contains("://");
    let h = if bare { format!("http://{h}") } else { h.to_string() };
    let Ok(mut u) = url::Url::parse(&h) else { return USUAL.into() };
    // "Listen on every address" is an instruction to the server, not a place.
    if matches!(u.host_str(), Some("0.0.0.0" | "[::]")) {
        let _ = u.set_host(Some("127.0.0.1"));
    }
    if bare && u.port().is_none() {
        let _ = u.set_port(Some(11434));
    }
    let at = u.as_str().trim_end_matches('/').to_string();
    if as_connection(Kind::Ollama, "Ollama", &at).local() { at } else { USUAL.into() }
}

fn as_connection(kind: Kind, name: &str, url: &str) -> Connection {
    Connection {
        id: String::new(), name: name.into(), kind, url: url.into(), chat_model: String::new(), typing_model: String::new(),
        key_saved: false, key_env: String::new(), longest_answer: None, context: None, wait_seconds: None, think: false, while_typing: None,
    }
}

fn find_at(kind: Kind, name: &str, url: String) -> Option<Found> {
    let models = wire::models(&as_connection(kind, name, &url), None, Duration::from_secs(2)).ok()?;
    let (chat_model, typing_model) = suggest(&models);
    Some(Found { kind, name: name.into(), url, models, chat_model, typing_model })
}

/// Which model for questions, which while typing: a model for code that chats
/// first, and the smallest one that can fill a gap. A model that runs elsewhere
/// is never the suggestion: the user has to choose it.
fn suggest(models: &[Model]) -> (String, String) {
    let models: Vec<&Model> = models.iter().filter(|m| m.away.is_none()).collect();
    let code = |m: &&Model| m.id.to_lowercase().contains("code") || m.id.to_lowercase().contains("devstral");
    let chats: Vec<&Model> = models.iter().copied().filter(|m| m.chats).collect();
    let chat = chats.iter().copied().find(code).or(chats.first().copied());
    let size = |m: &&Model| {
        let gb = m.label.rsplit(' ').nth(1).and_then(|x| x.parse::<f64>().ok()).unwrap_or(1e9);
        (gb * 1000.0) as u64
    };
    let fills = models.iter().copied().filter(|m| m.fills).min_by_key(size);
    let id = |m: Option<&Model>| m.map(|m| m.id.clone()).unwrap_or_default();
    (id(chat), id(fills.or(chat)))
}

// ---- Commands ----

/// Made at the first call, because the folder is known only once the app runs.
#[derive(Default)]
pub struct AiState(OnceLock<Result<Arc<Ai>, String>>);

impl AiState {
    fn get(&self, app: &tauri::AppHandle) -> Result<Arc<Ai>, String> {
        self.0
            .get_or_init(|| {
                let dir = app.path_resolver().app_config_dir().ok_or("This PC has no folder for settings.")?;
                let service = format!("{}.ai", app.config().tauri.bundle.identifier);
                let qu = app.state::<crate::editor_help::EditorHelp>().inner().clone();
                Ok(Arc::new(Ai::new(dir, Box::new(SystemKeys { service }), Box::new(qu))))
            })
            .clone()
    }
}

/// `(async)`: Tauri runs a plain command on the thread that draws the window,
/// and these wait for a key store, a disk or a network.
macro_rules! command {
    ($(#[$m:meta])* $name:ident($($arg:ident: $t:ty),*) -> $out:ty, |$ai:ident, $app:ident| $body:expr) => {
        $(#[$m])*
        #[tauri::command(async)]
        pub fn $name(app: tauri::AppHandle, state: tauri::State<'_, AiState>, $($arg: $t),*) -> Result<$out, String> {
            let $ai = state.get(&app)?;
            let $app = app;
            $body
        }
    };
}

command!(ai_settings() -> Public, |ai, _app| Ok(ai.public()));
command!(ai_enable(on: bool) -> Public, |ai, _app| ai.set_enabled(on));
command!(ai_save(connection: Connection, key: Option<String>) -> Public, |ai, _app| ai.save(connection, key));
command!(ai_remove(id: String) -> Public, |ai, _app| ai.remove(&id));
command!(ai_choose(id: String) -> Public, |ai, _app| ai.choose(&id));
command!(ai_limit(tokens: Option<u64>) -> Public, |ai, _app| ai.set_limit(tokens));
command!(ai_models(connection: Connection, key: Option<String>) -> Vec<Model>, |ai, _app| ai.models(&connection, key));
command!(ai_find() -> Vec<Found>, |ai, _app| ai.find());
command!(ai_record(day: String) -> Record, |ai, _app| Ok(ai.record(&day)));
command!(ai_measure(id: String, file: String, path: Option<String>) -> faster::Measured, |ai, _app| ai.measure(&id, &file, path.as_deref()));
command!(ai_stop(id: String) -> (), |ai, _app| { ai.stop(&id); Ok(()) });
command!(ai_ask(request: Request) -> Reply, |ai, app| {
    ai.ask(request, Arc::new(move |e| { let _ = app.emit_all("ai", e); }))
});

#[cfg(test)]
mod tests {
    use super::keys::MemoryKeys;
    use super::settings::{connection, temp_dir};
    use super::wire::mock::*;
    use super::*;
    use std::sync::mpsc;

    fn with(c: Connection, keys: Arc<MemoryKeys>, env: Option<(&'static str, &'static str)>) -> Arc<Ai> {
        let mut ai = Ai::new(temp_dir("ai"), Box::new(keys), Box::new(typing::tests::Small));
        ai.env = Box::new(move |n| env.filter(|(k, _)| *k == n).map(|(_, v)| v.to_string()));
        ai.save(c, None).unwrap();
        ai.set_enabled(true).unwrap();
        Arc::new(ai)
    }
    fn plain(c: Connection) -> Arc<Ai> {
        with(c, Arc::default(), None)
    }
    fn request(task: Task) -> Request {
        Request { id: "r1".into(), task, day: "2026-12-30".into(), allow: false }
    }
    fn write_code() -> Task {
        Task::Write { instruction: "one line".into(), before: "x = 1\n".into(), after: String::new(), about: Default::default() }
    }
    /// Asks and waits for the last event.
    fn ask(ai: &Arc<Ai>, r: Request) -> Result<(Reply, Vec<Event>), String> {
        let (tx, rx) = mpsc::channel();
        let tx = Mutex::new(tx);
        let reply = ai.ask(r, Arc::new(move |e| { let _ = tx.lock().unwrap().send(e); }))?;
        let mut all = vec![];
        if matches!(reply, Reply::Started { .. }) {
            loop {
                let e = rx.recv_timeout(Duration::from_secs(20)).expect("an end event always comes");
                let end = matches!(e, Event::End { .. } | Event::Failed { .. });
                all.push(e);
                if end { break; }
            }
        }
        Ok((reply, all))
    }
    fn answer(text: &str, end: &str) -> Reply2 {
        Reply2::Full(200, "text/event-stream", sse(&[
            &serde_json::json!({"choices":[{"delta":{"content":text},"finish_reason":end}]}).to_string(),
            r#"{"choices":[],"usage":{"prompt_tokens":100,"completion_tokens":20}}"#,
        ]) + "data: [DONE]\n\n")
    }
    use super::wire::mock::Reply as Reply2;
    use super::Reply;

    /// The mock, treated as a service on another computer.
    fn elsewhere(m: &Mock) -> Connection {
        Connection { name: "Lab (elsewhere)".into(), ..connection(Kind::Compatible, &m.url) }
    }

    #[test]
    fn while_off_nothing_is_sent_and_no_key_is_read() {
        let m = serve(vec![answer("x", "stop")]);
        // `broken`: reading a key would be an error of its own
        let mut c = connection(Kind::Compatible, &m.url);
        c.key_saved = true;
        let ai = plain(c);
        ai.set_enabled(false).unwrap();
        assert_eq!(ask(&ai, request(write_code())).unwrap_err(), OFF);
        assert_eq!(ai.find().unwrap_err(), OFF);
        assert_eq!(ai.models(&connection(Kind::Ollama, &m.url), None).unwrap_err(), OFF);
        assert!(m.asked.lock().unwrap().is_empty());
        // the same with the switch on does reach the service, so the check above can fail
        ai.set_enabled(true).unwrap();
        ask(&ai, request(write_code())).unwrap();
        assert_eq!(m.asked.lock().unwrap().len(), 1);
    }

    #[test]
    fn a_service_on_this_pc_answers_at_once_and_the_answer_is_clean_code() {
        let m = serve(vec![answer("Sure:\n```qu\ny = 2\n```\n", "stop")]);
        let ai = plain(connection(Kind::Compatible, &m.url));
        let (r, e) = ask(&ai, request(write_code())).unwrap();
        assert!(matches!(r, Reply::Started { local: true, .. }));
        match e.last().unwrap() {
            Event::End { text, note, used, .. } => {
                assert_eq!((text.as_str(), note, used.unwrap()), ("y = 2", &None, Used { input: 100, output: 20 }));
            }
            other => panic!("{other:?}"),
        }
        let rec = ai.record("2026-12-30");
        assert_eq!((rec.sent.len(), rec.sent[0].used, rec.today), (1, Some(Used { input: 100, output: 20 }), 0));
        assert_eq!((rec.tally["Test service"].requests, rec.tally["Test service"].output), (1, 20));
    }

    #[test]
    fn another_computer_is_asked_about_first_once_per_session() {
        let m = serve(vec![answer("y = 2", "stop"), answer("y = 3", "stop")]);
        let ai = plain(elsewhere(&m));
        let (r, _) = ask(&ai, request(write_code())).unwrap();
        let Reply::Confirm { sending } = r else { panic!("{r:?}") };
        assert!(!sending.local && sending.body.to_string().contains("x = 1") && sending.url.ends_with("/chat/completions"));
        assert!(m.asked.lock().unwrap().is_empty(), "nothing leaves before the yes");
        assert!(ai.record("2026-12-30").sent.is_empty());
        let yes = Request { allow: true, ..request(write_code()) };
        assert!(matches!(ask(&ai, yes).unwrap().1.last().unwrap(), Event::End { text, .. } if text == "y = 2"));
        assert!(matches!(ask(&ai, request(write_code())).unwrap().0, Reply::Started { local: false, .. }), "not asked twice");
        assert_eq!(ai.record("2026-12-30").today, 240, "counts for the daily limit");
        // nor sent again over a road that others can read
        let host = ai.public().connections[0].host.clone();
        ai.save(Connection { url: format!("https://{host}/v1"), ..elsewhere(&m) }, None).unwrap();
        assert!(matches!(ask(&ai, request(write_code())).unwrap().0, Reply::Confirm { .. }));
        // the yes was for this address, not for whatever the entry points to later
        ai.save(Connection { url: "https://other.example.com/v1".into(), ..elsewhere(&m) }, None).unwrap();
        assert!(matches!(ask(&ai, request(write_code())).unwrap().0, Reply::Confirm { .. }));
    }

    #[test]
    fn a_yes_is_for_the_text_that_was_shown() {
        let m = serve(vec![answer("y = 2", "stop")]);
        let ai = plain(elsewhere(&m));
        // a yes that nobody was asked for sends nothing
        let yes = || Request { allow: true, ..request(write_code()) };
        assert!(matches!(ask(&ai, yes()).unwrap().0, Reply::Confirm { .. }));
        // the model was changed after the text was shown: the new text is shown first
        ai.save(Connection { chat_model: "other".into(), ..elsewhere(&m) }, None).unwrap();
        let Reply::Confirm { sending } = ask(&ai, yes()).unwrap().0 else { panic!("sent what was not shown") };
        assert_eq!(sending.body["model"], "other");
        assert!(m.asked.lock().unwrap().is_empty());
        ask(&ai, yes()).unwrap();
        assert_eq!(body_of(&m.asked.lock().unwrap()[0]), sending.body);
    }

    #[test]
    fn a_cloud_model_of_the_ollama_on_this_pc_is_a_service_elsewhere() {
        const CLOUD: &str = r#"{"models":[{"name":"mine","remote_model":"gpt-oss:120b","remote_host":"https://ollama.com:443","details":{"context_length":131072},"capabilities":["completion","thinking"]}]}"#;
        for model in ["mine", "gpt-oss:120b-cloud"] {
            let tags = Reply2::Full(200, "application/json", CLOUD.replace("mine", model));
            let m = serve(vec![tags, line("y = 2")]);
            let ai = plain(Connection { chat_model: model.into(), ..connection(Kind::Ollama, &m.url) });
            let Reply::Confirm { sending } = ask(&ai, request(write_code())).unwrap().0 else { panic!("{model}: sent without a question") };
            assert_eq!((sending.host.as_str(), sending.local), ("ollama.com", false));
            assert_eq!(m.asked.lock().unwrap().len(), 1, "only the list of models was asked for");
            ask(&ai, Request { allow: true, ..request(write_code()) }).unwrap();
            assert!(ai.record("2026-12-30").today > 0, "counts for the daily limit");
            let shown = &ai.public().connections[0];
            assert_eq!((shown.host.as_str(), shown.local), ("ollama.com", false));
        }
    }

    #[test]
    fn a_change_of_text_that_is_not_qu_keeps_its_line_end() {
        let m = serve(vec![answer("new text", "stop")]);
        let ai = plain(connection(Kind::Compatible, &m.url));
        let about = prompts::About { prose: true, ..Default::default() };
        let t = Task::Change { instruction: "x".into(), selection: "old text\n".into(), before: "# T\n".into(), after: "next".into(), only_comments: false, about };
        assert!(matches!(ask(&ai, request(t)).unwrap().1.last().unwrap(), Event::End { text, .. } if text == "new text\n"));
    }

    /// The words the page uses (`ai.ts`), for every task.
    #[test]
    fn requests_of_the_page_are_understood() {
        for (json, name) in [
            (r#"{"id":"a","day":"2026-12-30","allow":true,"task":"chat","turns":[{"role":"user","text":"hi"}],"file":"x","selection":"","variables":"x: number","error":""}"#, "Question"),
            (r#"{"id":"a","day":"d","task":"fix","file":"x","error":"e"}"#, "Fix an error"),
            (r#"{"id":"a","day":"d","task":"write","instruction":"x","before":"","after":"","prose":false,"path":"C:/a.qu","session":["v"]}"#, "Write code"),
            (r#"{"id":"a","day":"d","task":"change","instruction":"x","selection":"y","before":"","after":"","only_comments":true}"#, "Change the selection"),
            (r#"{"id":"a","day":"d","task":"complete","before":"x","after":""}"#, "Suggestion"),
        ] {
            let r: Request = serde_json::from_str(json).unwrap_or_else(|e| panic!("{json}: {e}"));
            assert_eq!((r.task.name(), r.allow), (name, name == "Question"));
        }
        let c = r#"{"id":"o","name":"O","kind":"ollama","url":"http://127.0.0.1:1","chatModel":"m","typingModel":"","keySaved":false,"keyEnv":"","longestAnswer":null,"context":null,"waitSeconds":null,"think":false,"host":"ignored","local":true,"key":"none","keyVariable":""}"#;
        assert_eq!(serde_json::from_str::<Connection>(c).unwrap().chat_model, "m");
        let end = Event::End { id: "a".into(), text: "t".into(), note: None, used: Some(Used { input: 1, output: 2 }), service: "s".into(), model: "m".into() };
        assert_eq!(serde_json::to_value(end).unwrap(), serde_json::json!({"event":"end","id":"a","text":"t","note":null,"used":{"input":1,"output":2},"service":"s","model":"m"}));
        assert_eq!(serde_json::to_value(Event::Failed { id: "a".into(), error: "e".into(), stopped: true }).unwrap(), serde_json::json!({"event":"failed","id":"a","error":"e","stopped":true}));
        assert_eq!(serde_json::to_value(Reply::Started { service: "s".into(), model: "m".into(), local: true }).unwrap(), serde_json::json!({"state":"started","service":"s","model":"m","local":true}));
    }

    #[test]
    fn what_is_shown_as_sent_is_what_was_sent() {
        let m = serve(vec![answer("y = 2", "stop")]);
        let ai = plain(connection(Kind::Compatible, &m.url));
        ask(&ai, request(write_code())).unwrap();
        assert_eq!(ai.record("d").sent[0].body, body_of(&m.asked.lock().unwrap()[0]));
    }

    #[test]
    fn half_a_script_is_never_offered() {
        let m = serve(vec![answer("y = 2\nz =", "length"), answer("y = 2\nz =", "length")]);
        let ai = plain(connection(Kind::Compatible, &m.url));
        match ask(&ai, request(Task::Fix { file: "y = 1\nz = 2".into(), error: "no".into(), about: Default::default() })).unwrap().1.last().unwrap() {
            Event::Failed { error, .. } => assert!(error.contains("cut off") && error.contains("Longest answer"), "{error}"),
            other => panic!("{other:?}"),
        }
        // a cut answer to a question is still worth reading, with a note
        let q = Task::Chat { turns: vec![wire::Turn { role: "user".into(), text: "why".into() }], file: String::new(), selection: String::new(), error: String::new(), variables: String::new(), path: None };
        match ask(&ai, request(q)).unwrap().1.last().unwrap() {
            Event::End { note, .. } => assert!(note.as_ref().unwrap().contains("cut off")),
            other => panic!("{other:?}"),
        }
    }

    /// What the model was sent last, as one text.
    fn last_question(m: &Mock) -> String {
        let all = m.asked.lock().unwrap();
        body_of(all.last().unwrap())["messages"].as_array().unwrap().last().unwrap()["content"].as_str().unwrap().to_string()
    }

    #[test]
    fn code_that_qu_does_not_know_goes_back_to_the_model() {
        let m = serve(vec![answer("y = arange(3)", "stop"), answer("y = linspace(0, 2, 3)", "stop")]);
        let ai = plain(connection(Kind::Compatible, &m.url));
        let (_, e) = ask(&ai, request(write_code())).unwrap();
        let again: Vec<_> = e.iter().filter_map(|e| if let Event::Again { round, of, problems, .. } = e { Some((*round, *of, problems.clone())) } else { None }).collect();
        assert_eq!(again, [(1, 2, vec!["line 2: `arange` unknown".to_string()])]);
        assert!(matches!(e.last().unwrap(), Event::End { text, note: None, .. } if text == "y = linspace(0, 2, 3)"), "{e:?}");
        assert!(last_question(&m).contains("- in `y = arange(3)`: `arange` unknown"), "{}", last_question(&m));
        let rec = ai.record("d");
        assert_eq!((rec.sent.len(), rec.tally["Test service"].requests), (2, 2), "both are shown and counted");
        assert_eq!((rec.sent[0].correction, rec.sent[1].correction), (1, 0));
        assert_eq!(rec.sent[0].body, body_of(&m.asked.lock().unwrap()[1]));
    }

    #[test]
    fn a_review_holds_what_qu_and_the_model_find() {
        let one = "<finding line=\"2\" severity=\"warning\">\n<code>\ny = cos(x)\n</code>\n<why>\nWrong sign.\n</why>\n<fix>\ny = -cos(x)\n</fix>\n</finding>";
        let gone = "<finding line=\"9\" severity=\"error\">\n<code>\nq = 1\n</code>\n<why>\nNot there.\n</why>\n</finding>";
        // first in no form at all, then as asked; an answer that was cut off counts as far as it goes
        let m = serve(vec![answer("Looks good!", "stop"), answer(&format!("{one}\n{gone}\n<finding"), "length")]);
        let ai = plain(connection(Kind::Compatible, &m.url));
        let task = Task::Review { file: "x = 1\ny = cos(x)\nz = foo(y)\n".into(), found: vec![], about: Default::default() };
        let (_, e) = ask(&ai, request(task)).unwrap();
        assert!(e.iter().any(|e| matches!(e, Event::Again { round: 1, .. })));
        let Event::End { text, note, .. } = e.last().unwrap() else { panic!("{e:?}") };
        let r: serde_json::Value = serde_json::from_str(text).unwrap();
        assert_eq!((&r["dropped"], r["findings"].as_array().unwrap().len()), (&1.into(), 2));
        assert_eq!((&r["findings"][0]["from"], &r["findings"][0]["fix"], &r["findings"][0]["certain"]), (&2.into(), &"y = -cos(x)".into(), &false.into()));
        assert_eq!((&r["findings"][1]["from"], &r["findings"][1]["certain"]), (&3.into(), &true.into()));
        assert!(note.as_ref().unwrap().contains("cut off"));
        let asked = m.asked.lock().unwrap();
        assert!(asked[0].contains("2| y = cos(x)") && asked[0].contains("line 3: `foo` unknown"));
    }

    #[test]
    fn after_two_corrections_the_best_answer_comes_with_what_is_wrong() {
        let m = serve(vec![answer("y = one(two(3))", "stop"), answer("y = one(3)", "stop"), answer("y = one(two(four(3)))", "stop")]);
        let ai = plain(connection(Kind::Compatible, &m.url));
        match ask(&ai, request(write_code())).unwrap().1.last().unwrap() {
            Event::End { text, note, .. } => assert_eq!((text.as_str(), note.as_deref()), ("y = one(3)", Some("Qu still finds a mistake in it: line 2: one unknown."))),
            other => panic!("{other:?}"),
        }
        assert_eq!(m.asked.lock().unwrap().len(), 3);
        // a correction that fails does not take the first answer away
        let m = serve(vec![answer("y = one(3)", "stop"), answer("", "stop")]);
        let ai = plain(connection(Kind::Compatible, &m.url));
        match ask(&ai, request(write_code())).unwrap().1.last().unwrap() {
            Event::End { text, note, .. } => assert!(text == "y = one(3)" && note.as_ref().unwrap().contains("could not be corrected"), "{note:?}"),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_script_is_corrected_step_by_step() {
        let fix = || request(Task::Fix { file: "x = sinn(1)\ny = coss(x)\n".into(), error: "unknown function sinn".into(), about: Default::default() });
        let m = serve(vec![answer("x = sin(1)", "stop"), answer("<replace lines=\"1-1\">\nx = sin(1)\n</replace>", "stop"), answer("<replace lines=\"2-2\">\ny = cos(x)\n</replace>", "stop")]);
        let ai = plain(connection(Kind::Compatible, &m.url));
        let e = ask(&ai, fix()).unwrap().1;
        assert!(matches!(e.last().unwrap(), Event::End { text, note: None, .. } if text == "x = sin(1)\ny = cos(x)\n"), "{e:?}");
        let q = last_question(&m);
        assert!(q.contains("1| x = sin(1)\n2| y = coss(x)") && q.contains("- line 2: `coss` unknown"), "{q}");
        // never in the form asked for: nothing is offered
        let m = serve(vec![answer("no", "stop"), answer("no", "stop"), answer("no", "stop")]);
        let ai = plain(connection(Kind::Compatible, &m.url));
        assert!(matches!(ask(&ai, fix()).unwrap().1.last().unwrap(), Event::Failed { error, .. } if error.contains("did not answer in the form")));
    }

    #[test]
    fn comments_only_means_comments_only() {
        let task = || request(Task::Change { instruction: "comments".into(), selection: "x = 1\n".into(), before: String::new(), after: String::new(), only_comments: true, about: Default::default() });
        let m = serve(vec![answer("# one\nx = 2", "stop"), answer("# one\nx = 1", "stop")]);
        let ai = plain(connection(Kind::Compatible, &m.url));
        assert!(matches!(ask(&ai, task()).unwrap().1.last().unwrap(), Event::End { text, note: None, .. } if text == "# one\nx = 1\n"));
        let m = serve(vec![answer("x = 2", "stop"), answer("x = 2", "stop"), answer("x = 2", "stop")]);
        let ai = plain(connection(Kind::Compatible, &m.url));
        assert!(matches!(ask(&ai, task()).unwrap().1.last().unwrap(), Event::Failed { error, .. } if error.contains("not only its comments")));
    }

    #[test]
    fn an_answer_with_unknown_functions_says_so() {
        let chat = || request(Task::Chat { turns: vec![user("how".into())], file: "a = 1".into(), selection: String::new(), error: String::new(), variables: String::new(), path: None });
        let m = serve(vec![answer("Use:\n```qu\ny = arange(a)\n```\nor\n```python\nnp.arange(3)\n```", "stop"), answer("```qu\ny = sin(b)\n```", "stop")]);
        let ai = plain(connection(Kind::Compatible, &m.url));
        assert!(matches!(ask(&ai, chat()).unwrap().1.last().unwrap(), Event::End { note: Some(n), .. } if n == "Not everything in this code exists in Qu: arange unknown."));
        assert_eq!(in_words(&["unknown function `np_abs` -- did you mean abs?".into(), "`k` is not defined".into()]), "unknown function np_abs (did you mean abs?); k is not defined");
        assert!(matches!(ask(&ai, chat()).unwrap().1.last().unwrap(), Event::End { note: None, .. }));
    }

    #[test]
    fn the_daily_limit_stops_the_next_request_and_a_new_day_starts_at_zero() {
        let m = serve(vec![]);
        let ai = plain(elsewhere(&m));
        ai.set_limit(Some(1000)).unwrap();
        ai.count(&elsewhere(&m), false, "2026-12-30", Some(Used { input: 900, output: 100 }), Used::default(), "");
        let e = ask(&ai, request(write_code())).unwrap_err();
        assert!(e.contains("daily limit of 1000") && e.contains("1000 used today"), "{e}");
        let tomorrow = Request { day: "2026-12-31".into(), ..request(write_code()) };
        assert!(matches!(ask(&ai, tomorrow).unwrap().0, Reply::Confirm { .. }));
    }

    #[test]
    fn keys_saved_then_environment_and_a_plain_reason_when_missing() {
        let keys: Arc<MemoryKeys> = Arc::default();
        let c = Connection { id: "openai".into(), name: "OpenAI".into(), ..connection(Kind::Openai, "") };
        let ai = with(c.clone(), keys.clone(), None);
        let e = ask(&ai, request(write_code())).unwrap_err();
        assert!(e.contains("no key for OpenAI") && e.contains("OPENAI_API_KEY"), "{e}");
        let ai = with(c.clone(), keys.clone(), Some(("OPENAI_API_KEY", "sk-env")));
        assert_eq!(ai.key(&c).unwrap().as_deref(), Some("sk-env"));
        assert_eq!(ai.public().connections[0].key, "environment");
        let shown = ai.save(c.clone(), Some(" sk-typed \n".into())).unwrap();
        assert_eq!(shown.connections[0].key, "saved");
        let c = Settings::load(&ai.dir).connections[0].clone();
        assert_eq!(ai.key(&c).unwrap().as_deref(), Some("sk-typed"));
        assert!(!serde_json::to_string(&shown).unwrap().contains("sk-"), "the page never sees a key");
        assert!(!std::fs::read_to_string(ai.dir.join(settings::FILE)).unwrap().contains("sk-"));
        ai.save(c.clone(), Some(String::new())).unwrap();
        assert!(keys.all.lock().unwrap().is_empty());
        // a variable meant for OpenAI is not handed to some other server
        let other = connection(Kind::Compatible, "http://127.0.0.1:1/v1");
        assert_eq!(ai.key(&other).unwrap(), None);
    }

    #[test]
    fn a_key_does_not_follow_a_changed_address() {
        let keys: Arc<MemoryKeys> = Arc::default();
        let c = connection(Kind::Compatible, "https://one.example.com/v1");
        let ai = with(c.clone(), keys.clone(), None);
        ai.save(c.clone(), Some("sk-one".into())).unwrap();
        let moved = Connection { url: "https://two.example.com/v1".into(), key_saved: true, ..c.clone() };
        assert_eq!(ai.save(moved.clone(), None).unwrap().connections[0].key, "none");
        assert!(keys.all.lock().unwrap().is_empty());
        // neither when it is only tried out, before saving
        ai.save(c.clone(), Some("sk-one".into())).unwrap();
        let m = serve(vec![Reply2::Full(200, "application/json", r#"{"data":[]}"#.into())]);
        ai.models(&Connection { url: m.url.clone(), key_saved: true, ..c }, None).unwrap();
        assert!(!m.asked.lock().unwrap()[0].contains("sk-one"));
        let e = ai.save(connection(Kind::Compatible, "http://lab.example.com/v1"), Some("sk".into())).unwrap_err();
        assert!(e.contains("not encrypted"), "{e}");
    }

    const TAGS: &str = r#"{"models":[
        {"name":"tiny:1b-base","size":986060385,"details":{"parameter_size":"1.5B","context_length":4096},"capabilities":["completion","insert"]},
        {"name":"big","size":17741872154,"details":{"parameter_size":"27B","context_length":32768},"capabilities":["completion","thinking"]}]}"#;
    fn line(text: &str) -> Reply2 {
        Reply2::Full(200, "x", serde_json::json!({"message":{"content":text},"response":"","done":true,"done_reason":"stop"}).to_string() + "\n")
    }

    #[test]
    fn ollama_is_told_how_much_to_read_and_too_much_is_refused_here() {
        let m = serve(vec![Reply2::Full(200, "application/json", TAGS.into()), line("a"), line("b"), line("c")]);
        let ai = plain(connection(Kind::Ollama, &m.url));
        let ctx = |ai: &Arc<Ai>| ai.record("d").sent[0].body["options"]["num_ctx"].as_u64().unwrap();
        ask(&ai, request(write_code())).unwrap();
        assert_eq!(ctx(&ai), 8192);
        assert_eq!(ai.record("d").sent[0].body["think"], serde_json::json!(false), "quick by default");
        ask(&ai, request(Task::Fix { file: "v = 123456789\n".repeat(600), error: "x".into(), about: Default::default() })).unwrap();
        assert_eq!(ctx(&ai), 16384);
        ask(&ai, request(write_code())).unwrap();
        assert_eq!(ctx(&ai), 16384, "going back would load the model again");
        let e = ask(&ai, request(Task::Fix { file: "v = 123456789\n".repeat(6000), error: "x".into(), about: Default::default() })).unwrap_err();
        assert!(e.contains("too long for big") && e.contains("32768"), "{e}");
        assert_eq!(m.asked.lock().unwrap().len(), 4, "the list once, then three requests");
    }

    #[test]
    fn a_gap_is_filled_by_a_model_that_can() {
        let fill = Reply2::Full(200, "x", "{\"response\":\"sin(x)\",\"done\":true,\"done_reason\":\"stop\"}\n".into());
        let m = serve(vec![Reply2::Full(200, "application/json", TAGS.into()), fill]);
        let ai = plain(Connection { typing_model: "tiny:1b-base".into(), ..connection(Kind::Ollama, &m.url) });
        let e = ask(&ai, request(Task::Complete { before: "y = ".into(), after: "\nplot(x, y)".into(), auto: false, about: Default::default() })).unwrap().1;
        assert!(matches!(e.last().unwrap(), Event::End { text, .. } if text == "sin(x)"));
        let s = &ai.record("d").sent[0];
        assert!(s.url.ends_with("/api/generate"));
        assert_eq!((&s.body["prompt"], &s.body["suffix"]), (&serde_json::json!("y = "), &serde_json::json!("\nplot(x, y)")));
    }

    #[test]
    fn turning_ai_off_ends_what_is_running() {
        let m = serve(vec![Reply2::Slow(vec![(20_000, "never".into())])]);
        let ai = plain(connection(Kind::Compatible, &m.url));
        let ai2 = ai.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            ai2.set_enabled(false).unwrap();
        });
        let t = Instant::now();
        let e = ask(&ai, request(write_code())).unwrap().1;
        assert!(matches!(e.last().unwrap(), Event::Failed { stopped: true, .. }) && t.elapsed() < Duration::from_secs(3));
        assert!(ai.session.lock().unwrap().running.is_empty());
    }

    /// Turned off while a request is still being made ready (its key is read):
    /// nothing may go out afterwards.
    #[test]
    fn turning_ai_off_counts_for_a_request_that_is_just_starting() {
        let m = serve(vec![answer("y = 2", "stop")]);
        let ai = with(Connection { key_env: "SLOW".into(), ..connection(Kind::Compatible, &m.url) }, Arc::default(), None);
        let dir = ai.dir.clone();
        let mut ai = Arc::try_unwrap(ai).ok().unwrap();
        ai.env = Box::new(move |_| {
            // the switch goes off here, as another thread would do it
            let mut s = Settings::load(&dir);
            s.enabled = false;
            s.save(&dir).unwrap();
            None
        });
        assert_eq!(ask(&Arc::new(ai), request(write_code())).unwrap_err(), OFF);
        assert!(m.asked.lock().unwrap().is_empty());
    }

    #[test]
    fn a_request_stopped_while_the_model_thinks_is_counted() {
        let thought = "data: {\"choices\":[{\"delta\":{\"reasoning_content\":\"hm\"}}]}\n\n";
        let m = serve(vec![Reply2::Slow(vec![(1, thought.into()), (20_000, "never".into())])]);
        let ai = plain(elsewhere(&m));
        assert!(matches!(ask(&ai, request(write_code())).unwrap().0, Reply::Confirm { .. }));
        let (tx, rx) = mpsc::channel();
        let (ai2, tx) = (ai.clone(), Mutex::new(tx));
        ai.ask(Request { allow: true, ..request(write_code()) }, Arc::new(move |e| match e {
            Event::Thinking { id } => ai2.stop(&id),
            Event::Failed { stopped, .. } => tx.lock().unwrap().send(stopped).unwrap(),
            e => panic!("{e:?}"),
        })).unwrap();
        assert!(rx.recv_timeout(Duration::from_secs(20)).unwrap());
        assert!(ai.record("2026-12-30").today > 500, "the question was read, so it was paid for");
    }

    /// A language that fails on every check, as a bug in a check would.
    struct Breaks;
    impl typing::Language for Breaks {
        fn functions(&self) -> Arc<Vec<typing::Function>> { Arc::default() }
        fn check(&self, _: &str, _: Option<&str>) -> Option<Vec<typing::Problem>> { panic!("a bug") }
    }

    #[test]
    fn a_bug_ends_the_request_instead_of_leaving_the_page_waiting() {
        let m = serve(vec![answer("y = 2", "stop")]);
        let ai = Ai::new(temp_dir("ai"), Box::new(Arc::<MemoryKeys>::default()), Box::new(Breaks));
        ai.save(connection(Kind::Compatible, &m.url), None).unwrap();
        ai.set_enabled(true).unwrap();
        assert!(matches!(ask(&Arc::new(ai), request(write_code())).unwrap().1.last().unwrap(), Event::Failed { stopped: false, .. }));
    }

    /// Runs nothing; gives these results of `qu compare` one after the other.
    struct Compares(Mutex<Vec<&'static str>>);
    impl typing::Language for Compares {
        fn functions(&self) -> Arc<Vec<typing::Function>> { Arc::default() }
        fn check(&self, _: &str, _: Option<&str>) -> Option<Vec<typing::Problem>> { Some(vec![]) }
        fn run(&self, args: &[String], _: Option<&std::path::Path>, _: &Stop) -> Result<typing::Ran, String> {
            assert!(args[0] == "compare" && args.contains(&"--sandbox".into()) && args.contains(&"--dry-run".into()));
            assert_eq!(std::fs::read_to_string(&args[1]).unwrap(), "a = 1\nb = 2\n");
            Ok(typing::Ran { ok: true, out: self.0.lock().unwrap().remove(0).into(), errors: String::new() })
        }
    }
    const OTHER: &str = r#"{"same":false,"error":null,"different":[{"what":"b","why":"777, was 888"}],"skipped":[]}"#;
    const BETTER: &str = r#"{"same":true,"error":null,"different":[],"skipped":[],"variables":["a","b"],"lines":0,"figures":0,"files":0,"only_old":[],"old_seconds":[2.0],"new_seconds":[0.5],"faster":4.0}"#;

    fn make_faster(answers: Vec<Reply2>, results: Vec<&'static str>) -> (Vec<Event>, Vec<String>) {
        let m = serve(answers);
        let ai = Ai::new(temp_dir("ai"), Box::new(Arc::<MemoryKeys>::default()), Box::new(Compares(Mutex::new(results))));
        ai.save(connection(Kind::Compatible, &m.url), None).unwrap();
        ai.set_enabled(true).unwrap();
        let task = Task::Optimise { file: "a = 1\nb = 2\n".into(), times: "line 2: 1.9 s".into(), seconds: 2.0, memory: 0, about: Default::default() };
        let e = ask(&Arc::new(ai), request(task)).unwrap().1;
        let asked = m.asked.lock().unwrap().clone();
        (e, asked)
    }

    #[test]
    fn a_faster_version_is_offered_after_qu_has_compared_it() {
        let wrong = answer("<replace lines=\"2\">\nb = 777\n</replace>", "stop");
        let right = answer("<replace lines=\"2\">\nb = 1 + 1\n</replace>", "stop");
        let (e, asked) = make_faster(vec![wrong, right], vec![OTHER, BETTER]);
        let steps: Vec<&str> = e.iter().filter_map(|e| match e { Event::Comparing { .. } => Some("compare"), Event::Again { .. } => Some("again"), Event::End { .. } => Some("end"), _ => None }).collect();
        assert_eq!(steps, ["compare", "again", "compare", "end"]);
        let Event::End { text, .. } = e.last().unwrap() else { panic!() };
        let f: faster::Faster = serde_json::from_str(text).unwrap();
        // the second answer was for the original file, not for the wrong version
        assert_eq!((f.text.as_str(), f.old, f.new), ("a = 1\nb = 1 + 1\n", 2.0, 0.5));
        assert!(asked[0].contains("line 2: 1.9 s") && asked[0].contains("2| b = 2"));
        assert!(asked[1].contains("Different: b.") && !asked[1].contains("888"), "values of the user's data went to the model: {}", asked[1]);
    }

    #[test]
    fn a_version_with_other_results_is_never_offered() {
        let wrong = || answer("<replace lines=\"2\">\nb = 777\n</replace>", "stop");
        let (e, asked) = make_faster(vec![wrong(), wrong(), wrong()], vec![OTHER; 3]);
        assert!(matches!(e.last().unwrap(), Event::Failed { error, stopped: false, .. } if error.contains("other results") && error.contains("777, was 888")), "{e:?}");
        assert_eq!(asked.len(), 1 + ROUNDS);
        let (e, asked) = make_faster(vec![answer("<nothing/>", "stop")], vec![]);
        assert!(matches!(e.last().unwrap(), Event::Failed { error, .. } if error.contains("no way")) && asked.len() == 1);
        // the same text again is no new version
        let (e, _) = make_faster(vec![answer("<replace lines=\"2\">\nb = 2\n</replace>", "stop")], vec![]);
        assert!(matches!(e.last().unwrap(), Event::Failed { error, .. } if error.contains("no way")));
    }

    #[test]
    fn a_script_is_not_run_while_ai_is_off() {
        let ai = Ai::new(temp_dir("ai"), Box::new(Arc::<MemoryKeys>::default()), Box::new(Compares(Mutex::default())));
        assert_eq!(ai.measure("m", "a = 1", None).unwrap_err(), OFF);
    }

    /// `QU_BIN=... cargo test -- --ignored real_faster --nocapture`: the scripts
    /// of `private/ai_tasks/faster` with a model on this PC.
    #[test]
    #[ignore = "needs Ollama, QU_BIN and minutes"]
    fn real_faster() {
        let model = std::env::var("MODEL").unwrap_or("qwen3.8:27b".into());
        let qu = crate::editor_help::EditorHelp::default();
        let ai = Ai::new(temp_dir("ai"), Box::new(Arc::<MemoryKeys>::default()), Box::new(qu));
        ai.save(Connection { chat_model: model, wait_seconds: None, ..connection(Kind::Ollama, "http://127.0.0.1:11434") }, None).unwrap();
        ai.set_enabled(true).unwrap();
        let ai = Arc::new(ai);
        let dir = std::env::var("SCRIPTS").unwrap_or("../../private/ai_tasks/faster".into());
        let mut all: Vec<_> = std::fs::read_dir(dir).unwrap().flatten().map(|f| f.path()).filter(|p| p.extension().is_some_and(|e| e == "qu")).collect();
        all.sort();
        for p in all {
            let (file, path) = (std::fs::read_to_string(&p).unwrap(), p.to_string_lossy().into_owned());
            let name = p.file_stem().unwrap().to_string_lossy().into_owned();
            let m = match ai.measure("m", &file, Some(&path)) {
                Ok(m) => m,
                Err(e) => { eprintln!("== {name}: {e}"); continue }
            };
            let t = Instant::now();
            let task = Task::Optimise { file, times: m.times, seconds: m.seconds, memory: m.memory, about: prompts::About { path: Some(path), ..Default::default() } };
            let (tx, rx) = mpsc::channel();
            let tx = Mutex::new(tx);
            ai.ask(request(task), Arc::new(move |e| { let _ = tx.lock().unwrap().send(e); })).unwrap();
            loop {
                match rx.recv_timeout(Duration::from_secs(900)).unwrap() {
                    Event::Again { problems, .. } => eprintln!("   again ({:.0} s): {}", t.elapsed().as_secs_f64(), problems.join(" ")),
                    Event::Failed { error, .. } => { eprintln!("== {name}: nothing after {:.0} s: {error}", t.elapsed().as_secs_f64()); break }
                    Event::End { text, note, .. } => {
                        let f: faster::Faster = serde_json::from_str(&text).unwrap();
                        eprintln!("== {name}: {:.3} s -> {:.3} s after {:.0} s, {} {:?} {note:?}\n{}", f.old, f.new, t.elapsed().as_secs_f64(), f.same, f.open, f.text);
                        break;
                    }
                    _ => {}
                }
            }
        }
    }

    #[test]
    fn removing_a_service_removes_its_key_and_chooses_another() {
        let keys: Arc<MemoryKeys> = Arc::default();
        let ai = with(connection(Kind::Compatible, "https://a.example.com"), keys.clone(), None);
        let b = Connection { id: "b".into(), ..connection(Kind::Ollama, "http://127.0.0.1:11434") };
        ai.save(b, None).unwrap();
        ai.save(connection(Kind::Compatible, "https://a.example.com"), Some("k".into())).unwrap();
        assert_eq!(ai.public().active, "c1");
        let left = ai.remove("c1").unwrap();
        assert_eq!((left.active.as_str(), left.connections.len(), keys.all.lock().unwrap().len()), ("b", 1, 0));
        assert!(ai.choose("c1").is_err());
        let none = ai.remove("b").unwrap();
        assert_eq!(none.active, "");
        assert!(ask(&ai, request(write_code())).unwrap_err().contains("No AI service is chosen"));
    }

    #[test]
    fn where_ollama_listens() {
        for (set, at) in [
            (None, "http://127.0.0.1:11434"), (Some("0.0.0.0"), "http://127.0.0.1:11434"), (Some("127.0.0.1:5000"), "http://127.0.0.1:5000"),
            (Some("0.0.0.0:5000"), "http://127.0.0.1:5000"), (Some("http://localhost:7000/"), "http://localhost:7000"),
            // a server elsewhere is never contacted unasked
            (Some("lab.example.com:11434"), "http://127.0.0.1:11434"), (Some(":::"), "http://127.0.0.1:11434"),
        ] {
            assert_eq!(ollama_address(set), at, "{set:?}");
        }
    }

    #[test]
    fn suggested_models() {
        let m = |id: &str, gb: &str, chats, fills| Model { id: id.into(), label: format!("7B, {gb} GB"), chats, fills, ..Default::default() };
        let all = [m("llama", "4.0", true, false), m("qwen-coder:7b", "4.7", true, true), m("qwen-coder:1b-base", "1.0", false, true)];
        assert_eq!(suggest(&all), ("qwen-coder:7b".into(), "qwen-coder:1b-base".into()));
        assert_eq!(suggest(&all[..1]), ("llama".into(), "llama".into()));
        let cloud = [Model { away: Some("ollama.com".into()), ..m("qwen-coder:480b-cloud", "0.0", true, true) }];
        assert_eq!(suggest(&cloud), (String::new(), String::new()), "what leaves this PC is chosen by the user");
        assert_eq!(suggest(&[]), (String::new(), String::new()));
    }

    /// `cargo test -- --ignored real_ollama`: needs Ollama with both models.
    #[test]
    #[ignore = "needs Ollama with qwen2.5-coder:1.5b-base on this PC"]
    fn real_ollama_counts_no_more_tokens_than_estimated() {
        let c = Connection { chat_model: "qwen2.5-coder:1.5b-base".into(), wait_seconds: None, ..connection(Kind::Ollama, "http://127.0.0.1:11434") };
        let ai = plain(c);
        for file in std::fs::read_dir("../../engine/examples").unwrap().flatten().map(|f| f.path()).filter(|p| p.extension().is_some_and(|e| e == "qu")).take(25) {
            let text = std::fs::read_to_string(&file).unwrap();
            let guess = prompts::tokens(&text);
            let to = as_connection(Kind::Ollama, "Ollama", "http://127.0.0.1:11434");
            let call = wire::Call { to: &to, key: None, model: "qwen2.5-coder:1.5b-base", system: "", turns: &[], fill: Some((&text, "")), longest: 1, context: 16384, think: None, until: "" };
            let real = wire::run(&call, &Stop::default(), &mut |_| ()).unwrap().used.unwrap().input;
            eprintln!("{:>6} real {:>6} guessed  {}", real, guess, file.file_name().unwrap().to_string_lossy());
            assert!(real as u32 <= guess + 8, "{}", file.display());
        }
        ai.stop_all();
    }
}
