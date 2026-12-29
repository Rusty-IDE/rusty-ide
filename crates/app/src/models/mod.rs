//! Where models come from: the providers, and how each of them knows the user.
//!
//! `providers.rs` has the list of providers, `keys.rs` keeps the keys and sign-ins, and `accounts/` says how each provider
//! knows the user.
//!
//! # State it owns
//! The connections to the providers. All projects share them.

mod accounts;
mod keys;
mod providers;

use std::{path::Path, sync::Arc};

use async_trait::async_trait;
use rusty_core::{
    models::{Integration, Transport},
    protocol::ModelError,
};

use crate::{platform::Platform, programs::ProgramsOnDisk, Threads};

pub use self::{
    accounts::{Account, Accounts, InBrowser, Step, TakesKey, Way, Who},
    providers::Provider,
};
pub(crate) use self::{
    accounts::{CodexProgram, CodexSignIn},
    keys::Keys,
};

/// The providers and their models.
#[async_trait]
pub trait Models: Send + Sync {
    /// Every provider, in the order to show them. There is at least one.
    fn providers(&self) -> &'static [Provider];

    /// The user's account with a provider.
    fn account(&self, provider: &Provider) -> Arc<dyn Account>;

    /// Asks a provider which models the user can use.
    async fn list(&self, provider: &'static Provider) -> Result<OfferedModels, String>;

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
    copilot: Arc<dyn Integration>,
    codex: CodexProgram,
    pub(crate) threads: Threads,
}

impl ConnectedModels {
    /// `data` is the folder of the app, for its programs and the sign-in of Codex. `company` is the address of a company's own GitHub, or empty. When it is
    /// wrong, everyone's is used, and the second value tells the user.
    pub fn new(
        network: Arc<dyn Transport>,
        platform: &dyn Platform,
        data: &Path,
        threads: Threads,
        company: &str,
    ) -> Result<(Self, Option<String>), String> {
        let keys = Arc::new(Keys::new(
            platform.key_store(),
            CodexSignIn::new(data.join("codex")),
        ));
        let codex = CodexProgram {
            programs: Arc::new(ProgramsOnDisk(data.join("programs"))),
            program: platform.codex(),
        };
        let with = |company| {
            let (network, keys, codex) = (network.clone(), keys.clone(), codex.clone());
            Self::with(network, keys, codex, threads.clone(), company)
        };
        match with(company) {
            Ok(models) => Ok((models, None)),
            Err(why) => Ok((with("")?, Some(why))),
        }
    }

    pub(crate) fn with(
        network: Arc<dyn Transport>,
        keys: Arc<Keys>,
        codex: CodexProgram,
        threads: Threads,
        company: &str,
    ) -> Result<Self, String> {
        let copilot = providers::copilot(&network, &keys, company)?;
        Ok(Self {
            integrations: providers::integrations(&network, &keys, copilot.clone()),
            copilot,
            codex,
            network,
            keys,
            threads,
        })
    }
}

#[async_trait]
impl Models for ConnectedModels {
    fn providers(&self) -> &'static [Provider] {
        &providers::PROVIDERS
    }

    fn account(&self, provider: &Provider) -> Arc<dyn Account> {
        provider.account(self.copilot.clone(), self.codex.clone(), self.keys.clone())
    }

    async fn list(&self, provider: &'static Provider) -> Result<OfferedModels, String> {
        let name = provider.integration();
        let mut all = self.integrations.iter();
        let integration = all.find(|one| *one.name() == name).cloned();
        let integration = integration.ok_or("The core does not know this provider.")?;
        let account = self.account(provider);
        let asked = async move {
            let list = integration.list_models(&provider.credential()).await;
            list.map_err(|problem| match problem {
                ModelError::SignInNeeded => account.way().hint().into(),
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
}
