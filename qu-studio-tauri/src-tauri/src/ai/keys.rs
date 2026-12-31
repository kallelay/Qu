//! Where API keys live: the key store of the operating system, never a file.
//!
//! Windows Credential Manager, macOS Keychain, or the Secret Service on Linux
//! (GNOME Keyring, KWallet). A key is filed under the connection *and* the
//! address it is for, so changing the address of a connection can never send
//! an old key to a new host.

/// The three things Studio does with keys. A trait so tests need no real store.
pub trait Keys: Send + Sync {
    fn get(&self, name: &str) -> Result<Option<String>, String>;
    fn set(&self, name: &str, key: &str) -> Result<(), String>;
    fn remove(&self, name: &str) -> Result<(), String>;
}

/// The name users know the store by.
pub const STORE: &str = if cfg!(windows) {
    "Windows Credential Manager"
} else if cfg!(target_os = "macos") {
    "macOS Keychain"
} else {
    "system keyring"
};

/// A key is made of letters, digits and signs. Anything else came along when it
/// was copied, and no service would accept it.
pub fn check(key: &str) -> Result<(), String> {
    match key.chars().find(|c| !c.is_ascii_graphic()) {
        None => Ok(()),
        Some(c) => {
            let what = match c {
                _ if c.is_whitespace() => "a space or a line break".to_string(),
                _ if c.is_alphanumeric() => format!("the character {c}"),
                _ => "an invisible character or a sign that no key has".to_string(),
            };
            Err(format!("This is not a complete API key: it has {what} in it. Copy the key again, without anything around it."))
        }
    }
}

pub struct SystemKeys {
    /// Same for all keys of one installation, e.g. `com.qu.studio.ai`.
    pub service: String,
}

impl SystemKeys {
    fn entry(&self, name: &str) -> Result<keyring::Entry, String> {
        keyring::Entry::new(&self.service, name).map_err(|e| Self::problem(&e))
    }

    /// The library's error texts never hold the secret, except `BadEncoding`,
    /// which carries the bytes: that one is never printed.
    fn problem(e: &keyring::Error) -> String {
        let why = match e {
            keyring::Error::BadEncoding(_) => "the saved key is not readable text".to_string(),
            other => other.to_string(),
        };
        format!("The {STORE} did not answer: {why}. You can set the key as an environment variable instead.")
    }
}

impl Keys for SystemKeys {
    fn get(&self, name: &str) -> Result<Option<String>, String> {
        match self.entry(name)?.get_password() {
            Ok(k) => Ok(Some(k)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(Self::problem(&e)),
        }
    }

    fn set(&self, name: &str, key: &str) -> Result<(), String> {
        self.entry(name)?.set_password(key).map_err(|e| Self::problem(&e))?;
        // A store that accepts and forgets would look fine until the next start.
        match self.get(name)? {
            Some(back) if back == key => Ok(()),
            _ => Err(format!("The {STORE} did not keep the key.")),
        }
    }

    fn remove(&self, name: &str) -> Result<(), String> {
        match self.entry(name)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(Self::problem(&e)),
        }
    }
}

#[cfg(test)]
#[derive(Default)]
pub struct MemoryKeys {
    pub all: std::sync::Mutex<std::collections::HashMap<String, String>>,
    /// Behaves like a PC without a key store.
    pub broken: bool,
}

#[cfg(test)]
impl Keys for std::sync::Arc<MemoryKeys> {
    fn get(&self, name: &str) -> Result<Option<String>, String> {
        if self.broken {
            return Err("no key store".into());
        }
        Ok(self.all.lock().unwrap().get(name).cloned())
    }
    fn set(&self, name: &str, key: &str) -> Result<(), String> {
        if self.broken {
            return Err("no key store".into());
        }
        self.all.lock().unwrap().insert(name.into(), key.into());
        Ok(())
    }
    fn remove(&self, name: &str) -> Result<(), String> {
        self.all.lock().unwrap().remove(name);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_with_something_else_in_it_is_told_as_such_without_showing_it() {
        assert_eq!(check("sk-proj_A1.b=/+"), Ok(()));
        for (key, what) in [("sk-a b", "a space"), ("sk-a\nsk-b", "a line break"), ("sk-ä1", "the character ä"), ("sk-\u{200b}1", "an invisible character")] {
            let e = check(key).unwrap_err();
            assert!(e.contains(what) && !e.contains(key), "{e}");
        }
    }

    /// Uses the real store of this PC, with an entry of its own that it removes
    /// again: `cargo test -- --ignored the_system_store`.
    #[test]
    #[ignore = "writes one test entry to the key store of this PC and removes it"]
    fn the_system_store_keeps_changes_and_forgets_a_key() {
        let store = SystemKeys { service: "com.qu.studio.test".into() };
        let name = format!("test-{}@127.0.0.1", std::process::id());
        assert_eq!(store.get(&name).unwrap(), None);
        store.set(&name, "first-ä").unwrap();
        store.set(&name, "second").unwrap();
        assert_eq!(store.get(&name).unwrap().as_deref(), Some("second"));
        store.remove(&name).unwrap();
        assert_eq!(store.get(&name).unwrap(), None);
        store.remove(&name).unwrap(); // removing nothing is fine
    }
}
