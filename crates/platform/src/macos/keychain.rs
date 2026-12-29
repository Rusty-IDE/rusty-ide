//! The Keychain.

use std::sync::Arc;

use keyring_core::{CredentialStore, Entry, Error};
use rusty_app::platform::KeyStore;

/// Under which name the system lists our keys.
const SERVICE: &str = "Rusty IDE keys";

/// The Keychain of macOS.
///
/// Known weakness: it recognises the app by its signature. A build that is not signed looks new each time, so macOS asks the
/// user again.
pub struct Keychain;

impl KeyStore for Keychain {
    fn label(&self) -> &'static str {
        "the Keychain of this Mac"
    }

    /// Looks for a key that does not exist, for which macOS never asks the user.
    fn check(&self) -> Result<(), String> {
        self.read("check").map(drop)
    }

    fn read(&self, name: &str) -> Result<Option<String>, String> {
        match entry(name)?.get_password() {
            Ok(key) => Ok(Some(key)),
            Err(Error::NoEntry) => Ok(None),
            Err(problem) => Err(format!("the Keychain could not be read: {problem}")),
        }
    }

    fn write(&self, name: &str, key: &str) -> Result<(), String> {
        let written = entry(name)?.set_password(key);
        written.map_err(|problem| not_changed(&problem))
    }

    fn remove(&self, name: &str) -> Result<(), String> {
        match entry(name)?.delete_credential() {
            Ok(()) | Err(Error::NoEntry) => Ok(()),
            Err(problem) => Err(not_changed(&problem)),
        }
    }
}

fn not_changed(problem: &Error) -> String {
    format!("the Keychain could not be changed: {problem}")
}

fn entry(name: &str) -> Result<Entry, String> {
    let entry = store()?.build(SERVICE, name, None);
    entry.map_err(|problem| format!("the Keychain has no place for this key: {problem}"))
}

fn store() -> Result<Arc<CredentialStore>, String> {
    let store = apple_native_keyring_store::keychain::Store::new();
    store
        .map(|store| store as Arc<CredentialStore>)
        .map_err(|problem| format!("the Keychain does not answer: {problem}"))
}
