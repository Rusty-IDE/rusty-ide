//! The services that search the web for the agent.
//!
//! Each knows the user by an API key, like a provider of models, so it is an [`Account`] too. The core asks them in the order
//! of [`SERVICES`], skips those without a key, and ends with one that needs none.

use std::sync::Arc;

use rusty_core::{
    protocol::{CredentialName, SystemClock},
    web::{Exa, ExaWithoutKey, SearchService, Tavily, WebTools, WithKey},
};

use crate::{
    models::{Account, ConnectedModels, KeyAccount, Way, Who},
    Threads,
};

/// A service that the user can have a key for.
#[derive(Debug, Clone, Copy)]
pub struct Service {
    /// Its name for people.
    pub label: &'static str,
    /// Where the user gets a key.
    pub page: &'static str,
    /// The name of the key.
    key: &'static str,
    connect: fn(WithKey) -> Arc<dyn SearchService>,
}

/// In the order in which they are asked.
pub const SERVICES: [Service; 2] = [
    Service {
        label: "Tavily",
        page: "https://app.tavily.com",
        key: "search: tavily",
        connect: |way| Arc::new(Tavily(way)),
    },
    Service {
        label: "Exa",
        page: "https://dashboard.exa.ai/api-keys",
        key: "search: exa",
        connect: |account| {
            Arc::new(Exa {
                account,
                clock: Arc::new(SystemClock),
            })
        },
    },
];

/// The tools that search the web and read its pages.
pub(crate) fn tools(models: &ConnectedModels) -> WebTools {
    let with_key = SERVICES.map(|service| {
        (service.connect)(WithKey {
            network: models.network.clone(),
            credentials: models.keys.clone(),
            key: CredentialName(service.key.into()),
        })
    });
    let network = models.network.clone();
    let without_key: Arc<dyn SearchService> = Arc::new(ExaWithoutKey { network });
    WebTools::new(with_key.into_iter().chain([without_key]).collect())
}

/// The keys of the services, for the window.
#[derive(Clone)]
pub struct SearchKeys {
    account: Arc<dyn Fn(Service) -> Arc<dyn Account> + Send + Sync>,
    threads: Threads,
}

impl SearchKeys {
    /// `account` finds the account with a service.
    pub fn new(
        account: impl Fn(Service) -> Arc<dyn Account> + Send + Sync + 'static,
        threads: Threads,
    ) -> Self {
        Self {
            account: Arc::new(account),
            threads,
        }
    }

    pub(crate) fn of(models: &ConnectedModels) -> Self {
        let keys = models.keys.clone();
        let account = move |service: Service| -> Arc<dyn Account> {
            Arc::new(KeyAccount {
                keys: keys.clone(),
                credential: CredentialName(service.key.into()),
            })
        };
        Self::new(account, models.threads.clone())
    }

    /// Whether there is a key.
    pub async fn is_there(&self, service: Service) -> Result<bool, String> {
        let account = (self.account)(service);
        let who = self.threads.run(async move { account.who().await });
        Ok(who.await? != Who::Nobody)
    }

    /// Saves a key in place of the old one.
    pub async fn save(&self, service: Service, key: String) -> Result<(), String> {
        let account = (self.account)(service);
        let saved = async move {
            match account.way() {
                Way::Key(takes) => takes.save(key).await,
                other => Err(other.hint().into()),
            }
        };
        self.threads.run(saved).await
    }

    /// Forgets the key.
    pub async fn forget(&self, service: Service) -> Result<(), String> {
        let account = (self.account)(service);
        let forgotten = async move { account.sign_out().await };
        self.threads.run(forgotten).await
    }
}
