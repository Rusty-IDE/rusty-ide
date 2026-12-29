//! Where models come from: the providers, and how each of them knows the user.
//!
//! `providers.rs` has the list of providers, `keys.rs` keeps the API keys, and `codex_sign_in.rs` reads the sign-in of the
//! Codex program.
//!
//! # State it owns
//! The connections to the providers. All projects share them.

mod codex_sign_in;
mod keys;
mod providers;

use std::sync::Arc;

use async_trait::async_trait;
use rusty_core::{
    models::{Integration, Transport},
    protocol::{ModelError, Secret},
};

use crate::{platform::KeyStore, Threads};

pub use self::providers::{Provider, SignIn};
pub(crate) use self::{codex_sign_in::CodexSignIn, keys::Keys};

/// The providers and their models.
#[async_trait]
pub trait Models: Send + Sync {
    /// Every provider, in the order to show them. There is at least one.
    fn providers(&self) -> &'static [Provider];

    /// Where a new key is kept, for the user.
    fn key_place(&self) -> &'static str;

    /// Asks a provider which models the user can use.
    async fn list(&self, provider: &'static Provider) -> Result<OfferedModels, String>;

    /// Saves the API key of a provider, in place of the old one.
    async fn save_key(&self, provider: &'static Provider, key: String) -> Result<(), String>;

    /// The provider with this name. An older or newer version of the app may have saved one that this one does not know.
    fn provider(&self, name: &str) -> Result<&'static Provider, String> {
        let mut all = self.providers().iter();
        let found = all.find(|provider| provider.name == name);
        found.ok_or_else(|| format!("This version of Rusty does not know the provider “{name}”."))
    }
}

/// The models of one provider.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OfferedModels {
    /// In the order to show them.
    pub models: Vec<OfferedModel>,
    /// The name of the one the provider suggests, if any.
    pub suggested: Option<String>,
}

/// A model the user can pick.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OfferedModel {
    /// Its name with the provider.
    pub name: String,
    /// Its name for people.
    pub label: String,
}

/// The real ones, reached by the core.
pub struct ConnectedModels {
    pub(crate) network: Arc<dyn Transport>,
    pub(crate) keys: Arc<Keys>,
    pub(crate) integrations: Vec<Arc<dyn Integration>>,
    pub(crate) threads: Threads,
}

impl ConnectedModels {
    /// With the sign-in of Codex that this user has.
    pub fn new(network: Arc<dyn Transport>, store: Arc<dyn KeyStore>, threads: Threads) -> Self {
        Self::with(network, Keys::new(store, CodexSignIn::default()), threads)
    }

    pub(crate) fn with(network: Arc<dyn Transport>, keys: Keys, threads: Threads) -> Self {
        let keys = Arc::new(keys);
        Self {
            integrations: providers::integrations(&network, &keys),
            network,
            keys,
            threads,
        }
    }
}

#[async_trait]
impl Models for ConnectedModels {
    fn providers(&self) -> &'static [Provider] {
        &providers::PROVIDERS
    }

    fn key_place(&self) -> &'static str {
        self.keys.place()
    }

    async fn list(&self, provider: &'static Provider) -> Result<OfferedModels, String> {
        let name = provider.integration();
        let mut all = self.integrations.iter();
        let integration = all.find(|one| *one.name() == name).cloned();
        let integration = integration.ok_or("The core does not know this provider.")?;
        let asked = async move {
            let list = integration.list_models(&provider.credential()).await;
            list.map_err(|problem| match problem {
                ModelError::SignInNeeded => provider.how_to_sign_in().into(),
                other => other.to_string(),
            })
        };
        let list = self.threads.run(asked).await?;
        let models = list.models.into_iter().map(|model| OfferedModel {
            name: model.name.0,
            label: model.label,
        });
        Ok(OfferedModels {
            models: models.collect(),
            suggested: list.suggested.map(|name| name.0),
        })
    }

    async fn save_key(&self, provider: &'static Provider, key: String) -> Result<(), String> {
        let keys = self.keys.clone();
        let saved = async move { keys.save(provider.credential(), Secret::new(key)).await };
        self.threads.run(saved).await
    }
}
