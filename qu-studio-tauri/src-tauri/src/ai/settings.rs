//! The services a user has added, saved as `ai_settings.json` in Studio's own
//! configuration folder. The file holds no key: see `keys.rs`.

use super::keys::Keys;
use serde::{Deserialize, Serialize};
use std::net::IpAddr;
use std::path::Path;

pub const FILE: &str = "ai_settings.json";
/// Written by Studio up to 0.4.51; it held the keys as plain text.
pub const OLD_FILE: &str = "llm_provider_settings.json";

pub const OPENAI_URL: &str = "https://api.openai.com/v1";
pub const ANTHROPIC_URL: &str = "https://api.anthropic.com/v1";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// Ollama's own protocol: it alone can say how much text the model may read.
    Ollama,
    Openai,
    Anthropic,
    /// Anything that speaks OpenAI's chat protocol: LM Studio, llama.cpp, vLLM, a lab server.
    Compatible,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Connection {
    pub id: String,
    pub name: String,
    pub kind: Kind,
    /// Only for `Ollama` and `Compatible`; the two others have one fixed address.
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub chat_model: String,
    #[serde(default)]
    pub typing_model: String,
    /// The key store has a key for this connection. Kept here so that showing
    /// the settings does not have to open the key store.
    #[serde(default)]
    pub key_saved: bool,
    /// Environment variable to read the key from when none is saved.
    #[serde(default)]
    pub key_env: String,
    #[serde(default)]
    pub longest_answer: Option<u32>,
    /// Ollama only: how many tokens the model may read and write together.
    #[serde(default)]
    pub context: Option<u32>,
    #[serde(default)]
    pub wait_seconds: Option<u64>,
    /// Let a model on this PC reason before it answers. Better, and much slower.
    #[serde(default)]
    pub think: bool,
    /// Suggest while typing. Not set: yes on this PC, where it costs nothing
    /// and nothing leaves; no elsewhere, where every pause would send text.
    #[serde(default)]
    pub while_typing: Option<bool>,
}

impl Connection {
    pub fn base(&self) -> &str {
        match self.kind {
            Kind::Openai => OPENAI_URL,
            Kind::Anthropic => ANTHROPIC_URL,
            _ => self.url.trim().trim_end_matches('/'),
        }
    }

    /// `host` or `host:port` of the address.
    pub fn host(&self) -> String {
        match url::Url::parse(self.base()) {
            Ok(u) => match (u.host_str(), u.port()) {
                (Some(h), Some(p)) => format!("{h}:{p}"),
                (Some(h), None) => h.to_string(),
                _ => String::new(),
            },
            Err(_) => String::new(),
        }
    }

    /// Runs on this PC: nothing that is sent there leaves it.
    pub fn local(&self) -> bool {
        #[cfg(test)]
        if self.name.ends_with("(elsewhere)") {
            return false; // the mock service of a test, seen as another computer
        }
        let Ok(u) = url::Url::parse(self.base()) else { return false };
        match u.host() {
            Some(url::Host::Domain(d)) => d.eq_ignore_ascii_case("localhost"),
            Some(url::Host::Ipv4(ip)) => IpAddr::V4(ip).is_loopback(),
            Some(url::Host::Ipv6(ip)) => IpAddr::V6(ip).is_loopback(),
            None => false,
        }
    }

    /// This model runs on this PC. An Ollama on this PC hands the text for a
    /// cloud model on to another computer.
    pub fn runs_here(&self, model: &str) -> bool {
        self.local() && !(self.kind == Kind::Ollama && super::wire::away(model, None).is_some())
    }

    pub fn suggests(&self) -> bool {
        self.while_typing.unwrap_or(self.runs_here(&self.typing_model)) && !self.typing_model.trim().is_empty()
    }

    pub fn key_name(&self) -> String {
        format!("{}@{}", self.id, self.host())
    }

    pub fn key_env(&self) -> &str {
        match (self.kind, self.key_env.trim()) {
            (Kind::Openai, "") => "OPENAI_API_KEY",
            (Kind::Anthropic, "") => "ANTHROPIC_API_KEY",
            (_, name) => name,
        }
    }

    pub fn needs_key(&self) -> bool {
        matches!(self.kind, Kind::Openai | Kind::Anthropic)
    }

    /// A key is readable by everyone on the way when the address is `http`.
    pub fn may_send_key(&self) -> Result<(), String> {
        if self.base().starts_with("https://") || self.local() {
            Ok(())
        } else {
            Err(format!(
                "{} is not encrypted (http). Qu Studio sends a key only over https, or to this PC.",
                self.host()
            ))
        }
    }

    pub fn check(&self) -> Result<(), String> {
        if self.id.trim().is_empty() || self.name.trim().is_empty() {
            return Err("Give the service a name.".into());
        }
        if matches!(self.kind, Kind::Openai | Kind::Anthropic) {
            return Ok(());
        }
        let example = if self.kind == Kind::Ollama { "http://127.0.0.1:11434" } else { "http://127.0.0.1:1234/v1" };
        let bad = |why: &str| Err(format!("The address {why}. Example: {example}"));
        let Ok(u) = url::Url::parse(self.base()) else { return bad("is not complete") };
        if !matches!(u.scheme(), "http" | "https") {
            return bad("has to start with http:// or https://");
        }
        if u.host_str().unwrap_or("").is_empty() {
            return bad("names no computer");
        }
        if !u.username().is_empty() || u.password().is_some() {
            return bad("must not contain a password; use the key field");
        }
        if u.query().is_some() || u.fragment().is_some() {
            return bad("must not contain ? or #");
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub version: u32,
    /// The master switch. Off by default, and off for a file that lacks it.
    #[serde(default)]
    pub enabled: bool,
    /// Id of the connection in use; empty while none is chosen.
    #[serde(default)]
    pub active: String,
    #[serde(default)]
    pub connections: Vec<Connection>,
    /// Tokens per day for services that are not on this PC.
    #[serde(default)]
    pub daily_limit: Option<u64>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { version: 2, enabled: false, active: String::new(), connections: vec![], daily_limit: None }
    }
}

impl Settings {
    pub fn get(&self, id: &str) -> Option<&Connection> {
        self.connections.iter().find(|c| c.id == id)
    }

    /// Reads the settings. Anything unreadable means AI is off, never an error:
    /// a damaged file must not stop Studio, and must not turn AI on either.
    pub fn load(dir: &Path) -> Settings {
        Settings::load_to_change(dir).unwrap_or_default()
    }

    /// The same, before the file is written again. A file that is there and
    /// cannot be read just now (another program holds it) is an error: writing
    /// would replace the user's services with nothing.
    pub fn load_to_change(dir: &Path) -> Result<Settings, String> {
        match std::fs::read(dir.join(FILE)) {
            Ok(text) => Ok(serde_json::from_slice(&text).unwrap_or_default()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Settings::default()),
            Err(e) => Err(format!("The AI settings cannot be read just now ({e}). Nothing was changed. Try again.")),
        }
    }

    pub fn save(&self, dir: &Path) -> Result<(), String> {
        let fail = |e: std::io::Error| format!("Could not save the AI settings: {e}");
        std::fs::create_dir_all(dir).map_err(fail)?;
        let path = dir.join(FILE);
        // Damaged by hand, or written by a newer Studio: keep it for the user.
        if let Ok(old) = std::fs::read(&path) {
            if serde_json::from_slice::<Settings>(&old).is_err() {
                let _ = std::fs::rename(&path, dir.join("ai_settings.unreadable.json"));
            }
        }
        let text = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        // Written beside it and moved, so a crash cannot leave half a file.
        let part = dir.join("ai_settings.json.part");
        std::fs::write(&part, text).map_err(fail)?;
        std::fs::rename(&part, &path).map_err(fail)
    }
}

/// What the old settings file held. Only read, never written.
#[derive(Deserialize)]
struct Old {
    #[serde(default)]
    enabled: bool,
    #[serde(default)]
    provider: String,
    #[serde(default)]
    openai_model: String,
    #[serde(default)]
    anthropic_model: String,
    #[serde(default)]
    openai_api_key: Option<String>,
    #[serde(default)]
    anthropic_api_key: Option<String>,
}

/// Takes over the settings of Studio 0.4.51 and earlier: the services become
/// connections, the keys go to the key store, and the old file, which held them
/// as plain text, is deleted. If the key store refuses, the old file stays and
/// the returned text says so; the next start tries again.
pub fn take_over_old(dir: &Path, keys: &dyn Keys) -> Option<String> {
    let path = dir.join(OLD_FILE);
    let old: Old = serde_json::from_str(&std::fs::read_to_string(&path).ok()?).ok()?;
    let mut now = Settings::load(dir);
    let first_time = !dir.join(FILE).exists();
    if first_time {
        now.enabled = old.enabled;
    }
    let mut problem = None;
    for (name, id, kind, model, key) in [
        ("OpenAI", "openai", Kind::Openai, &old.openai_model, &old.openai_api_key),
        ("Anthropic", "anthropic", Kind::Anthropic, &old.anthropic_model, &old.anthropic_api_key),
    ] {
        let key = key.as_deref().map(str::trim).filter(|k| !k.is_empty());
        let used = old.provider == id;
        if key.is_none() && !used {
            continue;
        }
        if now.get(id).is_none() {
            now.connections.push(Connection {
                id: id.into(),
                name: name.into(),
                kind,
                url: String::new(),
                chat_model: model.clone(),
                typing_model: model.clone(),
                key_saved: false,
                key_env: String::new(),
                longest_answer: None,
                context: None,
                wait_seconds: None,
                think: false,
                while_typing: None,
            });
        }
        if first_time && used {
            now.active = id.into();
        }
        let c = now.connections.iter_mut().find(|c| c.id == id).expect("just added");
        if let (Some(key), false) = (key, c.key_saved) {
            match keys.set(&c.key_name(), key) {
                Ok(()) => c.key_saved = true,
                Err(e) => problem = Some(e),
            }
        }
    }
    if let Err(e) = now.save(dir) {
        return Some(e);
    }
    match problem {
        None => std::fs::remove_file(&path).err().map(|e| {
            format!("Your API keys are now in the {}, but the old file with a copy of them could not be deleted: {} ({e})", super::keys::STORE, path.display())
        }),
        Some(why) => Some(format!("{why} Your API keys are still in a plain file: {}", path.display())),
    }
}

#[cfg(test)]
pub fn connection(kind: Kind, url: &str) -> Connection {
    Connection {
        id: "c1".into(), name: "Test service".into(), kind, url: url.into(), chat_model: "big".into(),
        typing_model: "small".into(), key_saved: false, key_env: String::new(), longest_answer: None,
        context: None, wait_seconds: Some(5), think: false, while_typing: None,
    }
}

#[cfg(test)]
pub fn temp_dir(name: &str) -> std::path::PathBuf {
    use std::sync::atomic::{AtomicU32, Ordering};
    static N: AtomicU32 = AtomicU32::new(0);
    let d = std::env::temp_dir().join(format!("qu-ai-{name}-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[cfg(test)]
mod tests {
    use super::super::keys::MemoryKeys;
    use super::*;
    use std::sync::Arc;

    const OLD: &str = r#"{"enabled":true,"provider":"openai","openai_model":"gpt-6-luna","anthropic_model":"claude-haiku-5-5",
        "openai_api_key":"sk-old-one","anthropic_api_key":null}"#;

    #[test]
    fn a_new_installation_a_damaged_file_and_a_file_without_the_switch_are_off() {
        let d = temp_dir("off");
        assert!(!Settings::load(&d).enabled);
        std::fs::write(d.join(FILE), "{ not json").unwrap();
        assert!(!Settings::load(&d).enabled);
        std::fs::write(d.join(FILE), r#"{"version":2}"#).unwrap();
        assert!(!Settings::load(&d).enabled);
    }

    #[test]
    fn a_file_that_cannot_be_read_just_now_is_not_replaced() {
        let d = temp_dir("busy");
        std::fs::create_dir(d.join(FILE)).unwrap(); // reading a folder fails, and not with "not found"
        assert!(!Settings::load(&d).enabled);
        let e = Settings::load_to_change(&d).unwrap_err();
        assert!(e.contains("Nothing was changed"), "{e}");
    }

    #[test]
    fn a_cloud_model_of_ollama_does_not_run_here() {
        let mut c = connection(Kind::Ollama, "http://127.0.0.1:11434");
        assert!(c.runs_here("qwen3:8b") && c.suggests());
        for m in ["gpt-oss:120b-cloud", "glm-4.6:cloud", " kimi-k2:1t-cloud "] {
            assert!(!c.runs_here(m), "{m}");
            c.typing_model = m.into();
            assert!(!c.suggests(), "{m}: every pause would send text");
        }
        c.while_typing = Some(true);
        assert!(c.suggests(), "unless the user wants it");
        // the name says nothing at another kind of server
        assert!(connection(Kind::Compatible, "http://127.0.0.1:1234/v1").runs_here("my-cloud"));
    }

    #[test]
    fn a_damaged_file_is_kept_aside_when_new_settings_are_saved() {
        let d = temp_dir("damaged");
        std::fs::write(d.join(FILE), "{ mine, damaged").unwrap();
        Settings::default().save(&d).unwrap();
        assert_eq!(std::fs::read_to_string(d.join("ai_settings.unreadable.json")).unwrap(), "{ mine, damaged");
        assert_eq!(Settings::load(&d), Settings::default());
    }

    #[test]
    fn old_keys_move_to_the_key_store_and_the_plain_file_goes() {
        let d = temp_dir("move");
        std::fs::write(d.join(OLD_FILE), OLD).unwrap();
        let keys = Arc::new(MemoryKeys::default());
        assert_eq!(take_over_old(&d, &keys), None);
        assert!(!d.join(OLD_FILE).exists());
        assert_eq!(keys.get("openai@api.openai.com").unwrap().as_deref(), Some("sk-old-one"));
        let s = Settings::load(&d);
        assert!(s.enabled);
        assert_eq!((s.active.as_str(), s.connections.len()), ("openai", 1));
        assert_eq!(s.connections[0].chat_model, "gpt-6-luna");
        assert!(s.connections[0].key_saved);
        assert!(!std::fs::read_to_string(d.join(FILE)).unwrap().contains("sk-old-one"));
    }

    #[test]
    fn without_a_key_store_no_key_is_lost_and_the_user_is_told() {
        let d = temp_dir("nostore");
        std::fs::write(d.join(OLD_FILE), OLD).unwrap();
        let broken = Arc::new(MemoryKeys { broken: true, ..Default::default() });
        let said = take_over_old(&d, &broken).unwrap();
        assert!(said.contains(OLD_FILE) && !said.contains("sk-old-one"), "{said}");
        assert!(std::fs::read_to_string(d.join(OLD_FILE)).unwrap().contains("sk-old-one"));
        // the next start tries again, and does not undo what the user changed meanwhile
        let mut s = Settings::load(&d);
        s.enabled = false;
        s.save(&d).unwrap();
        let keys = Arc::new(MemoryKeys::default());
        assert_eq!(take_over_old(&d, &keys), None);
        let s = Settings::load(&d);
        assert!(!s.enabled && s.connections[0].key_saved && s.connections.len() == 1);
    }

    #[test]
    fn the_old_built_in_model_becomes_no_service_chosen() {
        let d = temp_dir("tiny");
        std::fs::write(d.join(OLD_FILE), r#"{"enabled":true,"provider":"local"}"#).unwrap();
        assert_eq!(take_over_old(&d, &Arc::new(MemoryKeys::default())), None);
        let s = Settings::load(&d);
        assert!(s.enabled && s.active.is_empty() && s.connections.is_empty());
    }

    #[test]
    fn only_this_pc_counts_as_local() {
        let local = |u: &str| connection(Kind::Compatible, u).local();
        assert!(local("http://localhost:1234/v1") && local("http://127.0.0.1:1") && local("http://[::1]:80/v1"));
        assert!(!local("http://192.168.1.5:11434") && !local("http://localhost.example.com") && !local("http://127.0.0.1.example.com"));
        assert!(!connection(Kind::Openai, "http://127.0.0.1").local(), "the address of OpenAI is fixed");
    }

    #[test]
    fn a_key_goes_only_over_https_or_to_this_pc() {
        let may = |u: &str| connection(Kind::Compatible, u).may_send_key().is_ok();
        assert!(may("https://lab.example.com/v1") && may("http://127.0.0.1:1234/v1"));
        assert!(!may("http://lab.example.com/v1") && !may("http://192.168.1.5/v1"));
    }

    #[test]
    fn an_incomplete_address_is_refused_with_an_example() {
        for u in ["", "127.0.0.1:1234", "ftp://x/v1", "http://", "http://me:pw@host/v1", "http://host/v1?key=1"] {
            let said = connection(Kind::Compatible, u).check().unwrap_err();
            assert!(said.contains("Example: http://127.0.0.1:1234/v1"), "{u}: {said}");
        }
        assert!(connection(Kind::Ollama, "http://127.0.0.1:11434/").check().is_ok());
    }
}
