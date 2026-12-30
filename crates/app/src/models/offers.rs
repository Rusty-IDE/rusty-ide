//! The models of every provider the user is signed in to, for all parts of the window.
//!
//! What a provider offers is kept in the [shared state](crate::state), so a list of models opens at once and nobody is asked
//! twice.

use std::sync::Arc;

use crate::{
    models::{Models, OfferedModels, Provider},
    state::{AppState, SharedState},
    Threads,
};

use super::ChosenModel;

/// What is known of the models of a provider.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Offer {
    /// The provider was asked, and did not answer yet.
    Asking,
    Listed(Arc<OfferedModels>),
    /// Why it cannot be asked, for the user.
    Problem(String),
}

/// See the module.
#[derive(Clone)]
pub struct Offers {
    pub models: Arc<dyn Models>,
    pub state: SharedState,
    pub threads: Threads,
}

impl Offers {
    /// Asks a provider for its models, in the background. It has none for nobody.
    pub fn ask(&self, provider: &Provider) {
        if !self.state.now().is_signed_in(provider) {
            self.state
                .change(|state| drop(state.offers.remove(&provider.name)));
            return;
        }
        self.keep(provider, Offer::Asking);
        let (offers, provider) = (self.clone(), provider.clone());
        self.threads.start(async move {
            let offer = match offers.models.list(&provider).await {
                Ok(list) => Offer::Listed(Arc::new(list)),
                Err(why) => Offer::Problem(why),
            };
            // The user may have signed out in the meantime.
            if offers.state.now().is_signed_in(&provider) {
                offers.keep(&provider, offer);
            }
        });
    }

    /// The same, but only when nothing is known yet, or asking failed.
    pub(crate) fn ask_first(&self, provider: &Provider) {
        match self.state.now().offers.get(&provider.name) {
            Some(Offer::Asking | Offer::Listed(_)) => {}
            None | Some(Offer::Problem(_)) => self.ask(provider),
        }
    }

    fn keep(&self, provider: &Provider, offer: Offer) {
        let name = provider.name.clone();
        self.state
            .change(|state| drop(state.offers.insert(name, offer)));
    }
}

impl AppState {
    /// What a provider offers, when that is known.
    pub fn offered(&self, provider: &str) -> Option<&Arc<OfferedModels>> {
        match self.offers.get(provider)? {
            Offer::Listed(list) => Some(list),
            Offer::Asking | Offer::Problem(_) => None,
        }
    }

    /// Whether the provider of a model said that it does not have it any more.
    pub fn is_gone(&self, model: &ChosenModel) -> bool {
        let list = self.offered(&model.provider);
        list.is_some_and(|list| list.models.iter().all(|one| one.name != model.name))
    }
}
