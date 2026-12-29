//! The accounts, for the window.

use std::sync::Arc;

use crate::{
    models::{Models, Provider},
    processes::Processes,
    state::SharedState,
    Threads,
};

use super::{sign_in::SignInOnPage, Account, Way, Who};

/// Does what the user wants with an account, and tells everyone through the shared state.
#[derive(Clone)]
pub struct Accounts {
    pub(crate) models: Arc<dyn Models>,
    pub(crate) processes: Processes,
    pub(crate) state: SharedState,
    pub(crate) threads: Threads,
}

impl Accounts {
    pub fn new(
        models: Arc<dyn Models>,
        processes: Processes,
        state: SharedState,
        threads: Threads,
    ) -> Self {
        Self {
            models,
            processes,
            state,
            threads,
        }
    }

    /// The account with this provider.
    pub fn of(&self, provider: &Provider) -> Arc<dyn Account> {
        self.models.account(provider)
    }

    /// Looks who is signed in.
    pub async fn check(&self, provider: &'static Provider) -> Result<Who, String> {
        let account = self.of(provider);
        let who = self.threads.run(async move { account.who().await }).await?;
        self.tell(provider, who.clone());
        Ok(who)
    }

    /// Saves an API key.
    pub async fn save_key(&self, provider: &'static Provider, key: String) -> Result<(), String> {
        let account = self.of(provider);
        let saved = async move {
            match account.way() {
                Way::Key(takes) => takes.save(key).await,
                other => Err(other.hint().into()),
            }
        };
        self.threads.run(saved).await?;
        self.tell(provider, Who::Somebody);
        Ok(())
    }

    /// Starts to sign in on a page of the provider. It goes on in the background.
    pub fn sign_in(&self, provider: &'static Provider) {
        self.processes
            .start(Arc::new(self.sign_in_on_page(provider)));
    }

    /// The same, but downloads first what is needed. Only after the user agreed.
    pub fn download_and_sign_in(&self, provider: &'static Provider) {
        let mut sign_in = self.sign_in_on_page(provider);
        sign_in.may_download = true;
        self.processes.start(Arc::new(sign_in));
    }

    fn sign_in_on_page(&self, provider: &'static Provider) -> SignInOnPage {
        SignInOnPage {
            provider,
            models: self.models.clone(),
            state: self.state.clone(),
            may_download: false,
        }
    }

    /// Ends a sign-in that waits for the user.
    pub fn cancel(&self, provider: &'static Provider) {
        self.processes.stop(provider.label);
    }

    /// Forgets the key or the sign-in.
    pub async fn sign_out(&self, provider: &'static Provider) -> Result<(), String> {
        let account = self.of(provider);
        let signed_out = self.threads.run(async move { account.sign_out().await });
        signed_out.await?;
        self.tell(provider, Who::Nobody);
        Ok(())
    }

    fn tell(&self, provider: &Provider, who: Who) {
        self.state
            .change(|state| drop(state.accounts.insert(provider.name, who)));
    }
}
