//! Where models come from: the providers, and how each of them knows the user.
//!
//! `providers.rs` has the list of providers, `own_server.rs` those the user adds (`server_kinds.rs` helps with it), `usage.rs` and `usages.rs`
//! how much of a subscription is used, `keys.rs` keeps the keys and sign-ins, and `accounts/` says how each provider knows the
//! user. `offers.rs` knows the models of all of them, and `chosen.rs` is the one the user picked.
//!
//! # State it owns
//! The connections to the providers. All projects share them.

mod accounts;
mod chosen;
mod keys;
mod offers;
mod own_server;
mod providers;
mod server_kinds;
mod usage;
mod usages;

use std::{path::Path, sync::Arc};

use async_trait::async_trait;
use rusty_core::{
    models::{Integration, ModelList, Transport},
    protocol::ModelError,
};

use crate::{
    platform::Platform, programs::ProgramsOnDisk, saved::Saved, settings::Settings, Threads,
};

/// How hard a model thinks. The core's own, because the app adds nothing to it.
pub use rusty_core::protocol::Effort;

pub use self::{
    accounts::{Account, Accounts, InBrowser, Step, TakesKey, Way, Who},
    chosen::{ChosenModel, PickedModel},
    offers::{Offer, Offers},
    own_server::{KeyWish, OwnServer, ServerSecrets, Speaks},
    providers::Provider,
    server_kinds::{ServerKind, SERVER_KINDS},
    usage::{Limit, Usage},
    usages::{FollowUsage, Told, Usages},
};
pub(crate) use self::{
    accounts::{CodexProgram, CodexSignIn, KeyAccount},
    keys::Keys,
    own_server::Connector,
};

/// The providers and their models.
#[async_trait]
pub trait Models: Send + Sync {
    /// Every provider, in the order to show them. There is at least one.
    fn providers(&self) -> Vec<Provider>;

    /// The user's account with a provider.
    fn account(&self, provider: &Provider) -> Arc<dyn Account>;

    /// Asks a provider which models the user can use.
    async fn list(&self, provider: &Provider) -> Result<OfferedModels, String>;

    /// Whether it tells how much of the subscription is used. Asks nobody.
    fn tells_usage(&self, provider: &Provider) -> bool;

    /// Asks how much of the subscription is used. `None` when the provider does not tell.
    async fn usage(&self, provider: &Provider) -> Result<Option<Usage>, String>;

    /// Keeps what the user entered for a server of theirs.
    async fn keep_secrets(&self, server: &OwnServer, secrets: ServerSecrets) -> Result<(), String>;

    /// The provider with this name. An older or newer version of the app may have saved one that this one does not know.
    fn provider(&self, name: &str) -> Result<Provider, String> {
        let mut all = self.providers().into_iter();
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
    /// How hard it can think, from little to much. Empty when that cannot be chosen.
    pub efforts: Vec<Effort>,
}

/// The real ones, reached by the core.
pub struct ConnectedModels {
    pub(crate) network: Arc<dyn Transport>,
    pub(crate) keys: Arc<Keys>,
    /// Those that Rusty knows by itself.
    pub(crate) integrations: Vec<Arc<dyn Integration>>,
    settings: Arc<dyn Saved<Settings>>,
    copilot: Arc<dyn Integration>,
    codex: CodexProgram,
    pub(crate) threads: Threads,
}

impl ConnectedModels {
    /// `data` is the folder of the app, for its programs and the sign-in of Codex. When the address of a company's GitHub is
    /// wrong, everyone's is used, and the second value tells the user.
    pub fn new(
        network: Arc<dyn Transport>,
        platform: &dyn Platform,
        data: &Path,
        threads: Threads,
        settings: Arc<dyn Saved<Settings>>,
    ) -> Result<(Self, Option<String>), String> {
        let keys = Arc::new(Keys::new(
            platform.key_store(),
            CodexSignIn::new(data.join("codex")),
        ));
        let codex = CodexProgram {
            programs: Arc::new(ProgramsOnDisk(data.join("programs"))),
            program: platform.codex(),
        };
        Self::with(network, keys, codex, threads, settings)
    }

    pub(crate) fn with(
        network: Arc<dyn Transport>,
        keys: Arc<Keys>,
        codex: CodexProgram,
        threads: Threads,
        settings: Arc<dyn Saved<Settings>>,
    ) -> Result<(Self, Option<String>), String> {
        let company = settings.now().providers.company_github;
        let (copilot, wrong_address) = match providers::copilot(&network, &keys, &company) {
            Ok(copilot) => (copilot, None),
            Err(why) => (providers::copilot(&network, &keys, "")?, Some(why)),
        };
        let models = Self {
            integrations: providers::integrations(&network, &keys, copilot.clone()),
            copilot,
            codex,
            network,
            keys,
            threads,
            settings,
        };
        Ok((models, wrong_address))
    }

    /// Reaches the servers of the user.
    pub(crate) fn connector(&self) -> Connector {
        Connector {
            network: self.network.clone(),
            keys: self.keys.clone(),
        }
    }

    fn integration(&self, provider: &Provider) -> Result<Arc<dyn Integration>, String> {
        if let Some(server) = &provider.server {
            return Ok(self.connector().connect(server));
        }
        let name = provider.integration();
        let mut all = self.integrations.iter();
        let integration = all.find(|one| *one.name() == name).cloned();
        integration.ok_or_else(|| "The core does not know this provider.".into())
    }
}

#[async_trait]
impl Models for ConnectedModels {
    fn providers(&self) -> Vec<Provider> {
        providers::all(self.settings.now().providers.own_servers)
    }

    fn account(&self, provider: &Provider) -> Arc<dyn Account> {
        provider.account(self.copilot.clone(), self.codex.clone(), self.keys.clone())
    }

    async fn list(&self, provider: &Provider) -> Result<OfferedModels, String> {
        let integration = self.integration(provider)?;
        let (account, credential) = (self.account(provider), provider.credential());
        let asked = async move {
            let list = integration.list_models(&credential).await;
            list.map_err(|problem| match problem {
                ModelError::SignInNeeded => account.way().hint().into(),
                other => other.to_string(),
            })
        };
        let listed = self.threads.run(asked).await.map(OfferedModels::from);
        match &provider.server {
            Some(server) if !server.model.trim().is_empty() => {
                // A server that lists nothing still answers, so its error does not matter here.
                Ok(listed.unwrap_or_default().and(server.model.trim()))
            }
            _ => listed,
        }
    }

    async fn keep_secrets(&self, server: &OwnServer, secrets: ServerSecrets) -> Result<(), String> {
        let (keys, server) = (self.keys.clone(), server.clone());
        let kept = async move { keys.keep(&server, secrets).await };
        self.threads.run(kept).await
    }

    fn tells_usage(&self, provider: &Provider) -> bool {
        let integration = self.integration(provider);
        integration.is_ok_and(|one| one.quota().is_some())
    }

    async fn usage(&self, provider: &Provider) -> Result<Option<Usage>, String> {
        let (integration, credential) = (self.integration(provider)?, provider.credential());
        let asked = async move {
            let Some(source) = integration.quota() else {
                return Ok(None);
            };
            let quota = source.quota(&credential).await;
            quota
                .map(|quota| Some(quota.into()))
                .map_err(|problem| problem.to_string())
        };
        self.threads.run(asked).await
    }
}

impl From<ModelList> for OfferedModels {
    fn from(list: ModelList) -> Self {
        let models = list.models.into_iter().map(|model| OfferedModel {
            name: model.name.0,
            label: model.label,
            efforts: model.efforts,
        });
        Self {
            models: models.collect(),
            suggested: list.suggested.map(|name| name.0),
        }
    }
}

impl OfferedModels {
    /// With a model the user knows of, when it is not listed.
    fn and(mut self, name: &str) -> Self {
        if self.models.iter().all(|model| model.name != name) {
            let model = OfferedModel {
                name: name.into(),
                label: name.into(),
                efforts: Vec::new(),
            };
            self.models.insert(0, model);
        }
        self
    }
}
