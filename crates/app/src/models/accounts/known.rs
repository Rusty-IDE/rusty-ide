//! The accounts, for the window.

use std::sync::Arc;

use crate::{
    models::{Offers, Provider},
    processes::Processes,
};

use super::{sign_in::SignInOnPage, Account, Way, Who};

/// Does what the user wants with an account, and tells everyone through the shared state.
#[derive(Clone)]
pub struct Accounts {
    /// Whoever signs in sees the models at once.
    pub offers: Offers,
    pub(crate) processes: Processes,
}

impl Accounts {
    pub fn new(offers: Offers, processes: Processes) -> Self {
        Self { offers, processes }
    }

    /// The account with this provider.
    pub fn of(&self, provider: &Provider) -> Arc<dyn Account> {
        self.offers.models.account(provider)
    }

    /// Looks who is signed in.
    pub async fn check(&self, provider: &Provider) -> Result<Who, String> {
        let account = self.of(provider);
        let who = self
            .offers
            .threads
            .run(async move { account.who().await })
            .await?;
        self.keep(provider, who.clone());
        self.offers.ask_first(provider);
        Ok(who)
    }

    /// Saves an API key.
    pub async fn save_key(&self, provider: &Provider, key: String) -> Result<(), String> {
        let account = self.of(provider);
        let saved = async move {
            match account.way() {
                Way::Key(takes) => takes.save(key).await,
                other => Err(other.hint().into()),
            }
        };
        self.offers.threads.run(saved).await?;
        self.tell(provider, Who::Somebody);
        Ok(())
    }

    /// Starts to sign in on a page of the provider. It goes on in the background.
    pub fn sign_in(&self, provider: &Provider) {
        self.processes
            .start(Arc::new(self.sign_in_on_page(provider)));
    }

    /// The same, but downloads first what is needed. Only after the user agreed.
    pub fn download_and_sign_in(&self, provider: &Provider) {
        let mut sign_in = self.sign_in_on_page(provider);
        sign_in.may_download = true;
        self.processes.start(Arc::new(sign_in));
    }

    fn sign_in_on_page(&self, provider: &Provider) -> SignInOnPage {
        SignInOnPage {
            provider: provider.clone(),
            accounts: self.clone(),
            may_download: false,
        }
    }

    /// Ends a sign-in that waits for the user.
    pub fn cancel(&self, provider: &Provider) {
        self.processes.stop(&provider.label);
    }

    /// Forgets the key or the sign-in.
    pub async fn sign_out(&self, provider: &Provider) -> Result<(), String> {
        let account = self.of(provider);
        let signed_out = self
            .offers
            .threads
            .run(async move { account.sign_out().await });
        signed_out.await?;
        self.tell(provider, Who::Nobody);
        Ok(())
    }

    /// Somebody else is signed in now, or nobody.
    pub(super) fn tell(&self, provider: &Provider, who: Who) {
        self.keep(provider, who);
        self.offers.ask(provider);
    }

    fn keep(&self, provider: &Provider, who: Who) {
        let name = provider.name.clone();
        self.offers
            .state
            .change(|state| drop(state.accounts.insert(name, who)));
    }
}
