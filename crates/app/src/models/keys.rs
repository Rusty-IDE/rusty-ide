//! The user's API keys and sign-ins.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, PoisonError},
};

use async_trait::async_trait;
use rusty_core::protocol::{CredentialError, CredentialName, Credentials, Secret};

use crate::{platform::KeyStore, threads::blocking};

use super::codex_sign_in::CodexSignIn;

/// The name of the sign-in of Codex. No key has such a name.
pub const CODEX: &str = "sign-in: codex";

/// Gives the core what it signs requests with.
pub struct Keys {
    store: Arc<dyn KeyStore>,
    /// Keys that were read already, so that the system asks the user only once.
    read: Mutex<HashMap<CredentialName, Secret>>,
    codex: CodexSignIn,
}

impl Keys {
    pub fn new(store: Arc<dyn KeyStore>, codex: CodexSignIn) -> Self {
        Self {
            store,
            read: Mutex::default(),
            codex,
        }
    }

    /// Where a new key goes, for the user.
    pub fn place(&self) -> &'static str {
        self.store.label()
    }

    pub async fn save(&self, name: CredentialName, key: Secret) -> Result<(), String> {
        let (store, saved) = (self.store.clone(), (name.clone(), key.clone()));
        blocking(move || store.write(&saved.0 .0, saved.1.reveal())).await?;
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
        let found = blocking(move || store.read(&wanted)).await;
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
