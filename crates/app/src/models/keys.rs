//! The user's API keys and sign-ins.

use std::{
    collections::HashMap,
    path::Path,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use async_trait::async_trait;
use rusty_core::protocol::{CredentialError, CredentialName, Credentials, Secret};

use crate::{platform::KeyStore, threads::blocking};

use super::accounts::{CodexSignIn, Who};

/// The name of the sign-in of Codex. No key has such a name.
pub const CODEX: &str = "sign-in: codex";

/// The name of the sign-in of Copilot.
pub const COPILOT: &str = "sign-in: copilot";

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

    /// Where the Codex program puts the sign-in.
    pub fn codex_folder(&self) -> &Path {
        self.codex.folder()
    }

    /// Whether there is a key or sign-in with this name.
    pub async fn who(&self, name: &CredentialName) -> Result<Who, String> {
        match self.get(name).await {
            Ok(_) => Ok(Who::Somebody),
            Err(CredentialError::Missing(_)) => Ok(Who::Nobody),
            Err(problem) => Err(problem.to_string()),
        }
    }

    pub async fn save(&self, name: &CredentialName, key: Secret) -> Result<(), String> {
        let (store, wanted, new) = (self.store.clone(), name.0.clone(), key.clone());
        blocking(move || store.write(&wanted, new.reveal())).await?;
        self.read().insert(name.clone(), key);
        Ok(())
    }

    pub async fn remove(&self, name: &CredentialName) -> Result<(), String> {
        if name.0 == CODEX {
            return self.codex.remove().map_err(|problem| problem.to_string());
        }
        let (store, wanted) = (self.store.clone(), name.0.clone());
        blocking(move || store.remove(&wanted)).await?;
        self.read().remove(name);
        Ok(())
    }

    fn read(&self) -> MutexGuard<'_, HashMap<CredentialName, Secret>> {
        self.read.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[async_trait]
impl Credentials for Keys {
    async fn get(&self, name: &CredentialName) -> Result<Secret, CredentialError> {
        if name.0 == CODEX {
            return self.codex.read(name);
        }
        let known = self.read().get(name).cloned();
        if let Some(key) = known {
            return Ok(key);
        }
        let (store, wanted) = (self.store.clone(), name.0.clone());
        let found = blocking(move || store.read(&wanted)).await;
        let key = found.map_err(CredentialError::Unavailable)?;
        let key = key.ok_or_else(|| CredentialError::Missing(name.clone()))?;
        let key = Secret::new(key);
        self.read().insert(name.clone(), key.clone());
        Ok(key)
    }

    /// Only a sign-in renews itself.
    async fn replace(&self, name: &CredentialName, secret: Secret) -> Result<(), CredentialError> {
        match name.0.as_str() {
            CODEX => self.codex.save(name, &secret),
            COPILOT => {
                let saved = self.save(name, secret).await;
                saved.map_err(CredentialError::Unavailable)
            }
            _ => {
                let why = "only the user changes a key".into();
                Err(CredentialError::Unavailable(why))
            }
        }
    }
}
