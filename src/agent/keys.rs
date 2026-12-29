//! The user's API keys and sign-ins.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, PoisonError},
};

use async_trait::async_trait;
use keyring_core::{CredentialStore, Error};
use rusty_core::protocol::{CredentialError, CredentialName, Credentials, Secret};
use tokio::task::spawn_blocking;

use super::codex_sign_in::CodexSignIn;

/// The name of the sign-in of Codex. No key has such a name.
pub const CODEX: &str = "sign-in: codex";

/// Under which name the system lists our keys.
const SERVICE: &str = "Rusty IDE keys";

/// Where keys are kept safe.
///
/// The user may be asked first, so both can take long.
pub trait KeyStore: Send + Sync {
    /// The key with this name, if there is one.
    fn read(&self, name: &str) -> Result<Option<String>, String>;
    /// Saves a key, in place of the old one.
    fn write(&self, name: &str, key: &str) -> Result<(), String>;
}

/// Gives the core what it signs requests with.
pub struct Keys {
    store: Arc<dyn KeyStore>,
    /// Keys that were read already, so that the system asks the user only once.
    read: Mutex<HashMap<CredentialName, Secret>>,
    codex: CodexSignIn,
}

impl Keys {
    pub fn new(store: Box<dyn KeyStore>, codex: CodexSignIn) -> Self {
        Self {
            store: store.into(),
            read: Mutex::default(),
            codex,
        }
    }

    pub async fn save(&self, name: CredentialName, key: Secret) -> Result<(), String> {
        let (store, saved) = (self.store.clone(), (name.clone(), key.clone()));
        let done = spawn_blocking(move || store.write(&saved.0 .0, saved.1.reveal()));
        done.await.map_err(|problem| problem.to_string())??;
        self.remember(name, key);
        Ok(())
    }

    fn remember(&self, name: CredentialName, key: Secret) {
        let mut read = self.read.lock().unwrap_or_else(PoisonError::into_inner);
        read.insert(name, key);
    }

    fn known(&self, name: &CredentialName) -> Option<Secret> {
        let read = self.read.lock().unwrap_or_else(PoisonError::into_inner);
        read.get(name).cloned()
    }
}

#[async_trait]
impl Credentials for Keys {
    async fn get(&self, name: &CredentialName) -> Result<Secret, CredentialError> {
        if name.0 == CODEX {
            return self.codex.read(name);
        }
        if let Some(key) = self.known(name) {
            return Ok(key);
        }
        let (store, wanted) = (self.store.clone(), name.0.clone());
        let found = spawn_blocking(move || store.read(&wanted)).await;
        let found = found.unwrap_or_else(|problem| Err(problem.to_string()));
        let key = found.map_err(CredentialError::Unavailable)?;
        let key = key.ok_or_else(|| CredentialError::Missing(name.clone()))?;
        let key = Secret::new(key);
        self.remember(name.clone(), key.clone());
        Ok(key)
    }

    /// Only a sign-in renews itself.
    async fn replace(&self, name: &CredentialName, secret: Secret) -> Result<(), CredentialError> {
        if name.0 == CODEX {
            return self.codex.save(&secret);
        }
        let why = "only the user changes a key".into();
        Err(CredentialError::Unavailable(why))
    }
}

/// The Keychain of macOS.
///
/// Known weakness: it recognises the app by its signature. A build that is not signed looks new each time, so macOS asks the
/// user again.
pub struct Keychain;

impl KeyStore for Keychain {
    fn read(&self, name: &str) -> Result<Option<String>, String> {
        match entry(name)?.get_password() {
            Ok(key) => Ok(Some(key)),
            Err(Error::NoEntry) => Ok(None),
            Err(problem) => Err(format!("the Keychain could not be read: {problem}")),
        }
    }

    fn write(&self, name: &str, key: &str) -> Result<(), String> {
        let written = entry(name)?.set_password(key);
        written.map_err(|problem| format!("the Keychain could not be changed: {problem}"))
    }
}

fn entry(name: &str) -> Result<keyring_core::Entry, String> {
    let entry = store()?.build(SERVICE, name, None);
    entry.map_err(|problem| format!("the Keychain has no place for this key: {problem}"))
}

#[cfg(target_os = "macos")]
fn store() -> Result<Arc<CredentialStore>, String> {
    let store = apple_native_keyring_store::keychain::Store::new();
    store
        .map(|store| store as Arc<CredentialStore>)
        .map_err(|problem| format!("the Keychain does not answer: {problem}"))
}

#[cfg(not(target_os = "macos"))]
fn store() -> Result<Arc<CredentialStore>, String> {
    Err("API keys can only be saved on macOS so far".into())
}
