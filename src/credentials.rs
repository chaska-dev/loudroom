//! Secrets stored in the Windows Credential Manager.
//!
//! These types do not implement `Debug` on purpose, so secrets cannot be logged by accident.

use std::time::{SystemTime, UNIX_EPOCH};

use keyring::Entry;
use serde::{Deserialize, Serialize, de::DeserializeOwned};

const SERVICE: &str = "loudroom";
/// Name used before the app was called Loudroom.
const OLD_SERVICE: &str = "discordgif";
const APP_ENTRY: &str = "discord-app";
const TOKENS_ENTRY: &str = "discord-tokens";
/// Refresh a bit early so a token never expires mid-handshake.
const EXPIRY_MARGIN_SECONDS: u64 = 300;

#[derive(Clone, Serialize, Deserialize)]
pub struct AppCredentials {
    pub client_id: String,
    pub client_secret: String,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Tokens {
    pub access_token: String,
    pub refresh_token: String,
    /// Unix time in seconds.
    pub expires_at: u64,
}

impl Tokens {
    pub fn new(access_token: String, refresh_token: String, expires_in: u64) -> Self {
        Self {
            access_token,
            refresh_token,
            expires_at: unix_now().saturating_add(expires_in),
        }
    }

    pub fn is_fresh(&self) -> bool {
        self.expires_at > unix_now().saturating_add(EXPIRY_MARGIN_SECONDS)
    }
}

pub fn load_app() -> Result<Option<AppCredentials>, keyring::Error> {
    load(APP_ENTRY)
}

pub fn save_app(app: &AppCredentials) -> Result<(), keyring::Error> {
    save(APP_ENTRY, app)
}

pub fn load_tokens() -> Result<Option<Tokens>, keyring::Error> {
    load(TOKENS_ENTRY)
}

pub fn save_tokens(tokens: &Tokens) -> Result<(), keyring::Error> {
    save(TOKENS_ENTRY, tokens)
}

pub fn clear_tokens() -> Result<(), keyring::Error> {
    delete(TOKENS_ENTRY)
}

fn load<T: DeserializeOwned>(name: &str) -> Result<Option<T>, keyring::Error> {
    // An unreadable entry is treated as missing, so the user is asked again.
    Ok(read(SERVICE, OLD_SERVICE, name)?.and_then(|bytes| serde_json::from_slice(&bytes).ok()))
}

/// Moves the entry to the current name the first time it is read.
fn read(service: &str, old_service: &str, name: &str) -> Result<Option<Vec<u8>>, keyring::Error> {
    let entry = Entry::new(service, name)?;
    match entry.get_secret() {
        Ok(bytes) => return Ok(Some(bytes)),
        Err(keyring::Error::NoEntry) => {}
        Err(error) => return Err(error),
    }
    let old = Entry::new(old_service, name)?;
    match old.get_secret() {
        Ok(bytes) => {
            entry.set_secret(&bytes)?;
            old.delete_credential()?;
            Ok(Some(bytes))
        }
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(error) => Err(error),
    }
}

fn save<T: Serialize>(name: &str, value: &T) -> Result<(), keyring::Error> {
    let bytes = serde_json::to_vec(value).expect("credentials always serialize");
    Entry::new(SERVICE, name)?.set_secret(&bytes)
}

/// Also deletes the entry with the old name, or it would come back.
fn delete(name: &str) -> Result<(), keyring::Error> {
    for service in [SERVICE, OLD_SERVICE] {
        match Entry::new(service, name)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => {}
            Err(error) => return Err(error),
        }
    }
    Ok(())
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moves_entries_from_the_old_name() {
        let service = format!("loudroom-test-{}", std::process::id());
        let old_service = format!("{service}-old");
        let old = Entry::new(&old_service, "entry").unwrap();
        old.set_secret(b"value").unwrap();
        for _ in 0..2 {
            let moved = read(&service, &old_service, "entry").unwrap();
            assert_eq!(moved.as_deref(), Some(b"value".as_slice()));
        }
        assert!(matches!(old.get_secret(), Err(keyring::Error::NoEntry)));
        let entry = Entry::new(&service, "entry").unwrap();
        entry.delete_credential().unwrap();
        assert_eq!(read(&service, &old_service, "entry").unwrap(), None);
    }

    #[test]
    fn tokens_expire_before_the_real_deadline() {
        assert!(Tokens::new("a".into(), "r".into(), 604_800).is_fresh());
        assert!(!Tokens::new("a".into(), "r".into(), EXPIRY_MARGIN_SECONDS).is_fresh());
    }
}
