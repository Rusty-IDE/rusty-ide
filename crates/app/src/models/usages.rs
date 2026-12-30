//! How much is used of the subscriptions, for all parts of the window.
//!
//! What a provider told last is kept in the [shared state](crate::state). [`FollowUsage`] asks again every few minutes about
//! the one the user looks at.

use std::{sync::Arc, time::Duration};

use async_trait::async_trait;

use crate::{
    memory::Memory,
    models::{Models, Provider, Usage, Who},
    processes::{Process, SignsOfLife},
    saved::Saved,
    state::{AppState, SharedState},
    Threads,
};

use super::{usage::time_now, Offers};

/// How often a provider is asked.
const EVERY: Duration = Duration::from_secs(5 * 60);

/// What a provider told last about a subscription.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Told {
    /// `None` until it answered for the first time.
    pub usage: Option<Usage>,
    /// Why the last question failed, for the user.
    pub problem: Option<String>,
    /// When it answered last, such as "14:05".
    pub at: String,
    /// Whether it is being asked now.
    pub is_asked: bool,
}

/// See the module.
#[derive(Clone)]
pub struct Usages {
    pub models: Arc<dyn Models>,
    pub memory: Arc<dyn Saved<Memory>>,
    pub state: SharedState,
    pub threads: Threads,
}

impl Usages {
    /// They ask the same providers as the offers.
    pub fn new(offers: &Offers, memory: Arc<dyn Saved<Memory>>) -> Self {
        let Offers {
            models,
            state,
            threads,
        } = offers.clone();
        Self {
            models,
            memory,
            state,
            threads,
        }
    }

    /// The providers that tell it.
    pub fn providers(&self) -> Vec<Provider> {
        let mut all = self.models.providers();
        all.retain(|provider| self.models.tells_usage(provider));
        all
    }

    /// The one the user looks at: the one picked last, or the first one with an account.
    pub fn looked_at(&self) -> Option<Provider> {
        let (state, picked) = (self.state.now(), self.memory.now().usage_of);
        let mut known = self.providers();
        known.retain(|provider| state.is_signed_in(provider));
        let place = known
            .iter()
            .position(|one| Some(&one.name) == picked.as_ref());
        (!known.is_empty()).then(|| known.swap_remove(place.unwrap_or_default()))
    }

    /// Looks at another one from now on.
    pub fn look_at(&self, provider: &Provider) -> Result<(), String> {
        let name = provider.name.clone();
        self.memory
            .change(Box::new(move |memory| memory.usage_of = Some(name)))?;
        self.ask(provider);
        Ok(())
    }

    /// Asks a provider, in the background. What it told before stays until it answers.
    pub fn ask(&self, provider: &Provider) {
        self.change(provider, |told| told.is_asked = true);
        let (usages, provider) = (self.clone(), provider.clone());
        self.threads.start(async move {
            let answer = usages.models.usage(&provider).await;
            usages.change(&provider, |told| {
                told.is_asked = false;
                match answer {
                    Ok(usage) => {
                        (told.usage, told.problem) = (usage, None);
                        told.at = time_now();
                    }
                    Err(why) => told.problem = Some(why),
                }
            });
        });
    }

    fn change(&self, provider: &Provider, edit: impl FnOnce(&mut Told)) {
        self.state
            .change(|state| edit(state.usages.entry(provider.name.clone()).or_default()));
    }
}

impl AppState {
    /// Whether the user has an account with this provider, as far as it is known.
    pub fn is_signed_in(&self, provider: &Provider) -> bool {
        let who = self.accounts.get(&provider.name);
        who.is_some_and(|who| *who != Who::Nobody)
    }
}

/// Asks every few minutes, and at once when somebody signs in.
pub struct FollowUsage(pub Usages);

#[async_trait]
impl Process for FollowUsage {
    fn name(&self) -> &'static str {
        "Usage"
    }

    fn patience(&self) -> Option<Duration> {
        None
    }

    async fn run(&self, _: SignsOfLife) -> Result<(), String> {
        let mut changes = self.0.state.changes();
        loop {
            let looked_at = self.0.looked_at();
            if let Some(provider) = &looked_at {
                self.0.ask(provider);
            }
            // Picking another one asks by itself.
            let another = changes.wait_for(|state| {
                looked_at
                    .as_ref()
                    .is_none_or(|one| !state.is_signed_in(one))
                    && self.0.providers().iter().any(|one| state.is_signed_in(one))
            });
            drop(tokio::time::timeout(EVERY, another).await);
        }
    }
}
