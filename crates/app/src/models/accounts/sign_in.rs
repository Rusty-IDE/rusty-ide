//! Signing in on a page of the provider, in the background.

use std::{
    sync::{Arc, OnceLock},
    time::Duration,
};

use async_trait::async_trait;

use crate::{
    models::{Models, Provider},
    processes::{Process, SignsOfLife},
    state::SharedState,
};

use super::{Step, Way};

/// The process. While it waits, what the user has to do is in the shared state.
pub struct SignInOnPage {
    pub provider: &'static Provider,
    pub models: Arc<dyn Models>,
    pub state: SharedState,
    /// Whether the user agreed to download what is needed.
    pub may_download: bool,
}

#[async_trait]
impl Process for SignInOnPage {
    fn name(&self) -> &'static str {
        let Provider { label, .. } = self.provider;
        label
    }

    /// The provider ends it sooner, when the code is no longer valid.
    fn patience(&self) -> Option<Duration> {
        Some(Duration::from_secs(60 * 60))
    }

    async fn run(&self, signs: SignsOfLife) -> Result<(), String> {
        let account = self.models.account(self.provider);
        let Way::Browser(browser) = account.way() else {
            return Err(account.way().hint().into());
        };
        if self.may_download && browser.needs().is_some() {
            browser.download(&signs).await?;
        }
        signs.tell("Signing in");
        let shown = Shown {
            provider: self.provider.name,
            state: &self.state,
            step: OnceLock::new(),
        };
        let who = browser.sign_in(&|step| shown.show(step, &signs)).await?;
        self.state
            .change(|state| drop(state.accounts.insert(self.provider.name, who)));
        signs.tell("Signed in");
        Ok(())
    }
}

/// Takes the step away when the sign-in ends, also when the user stops it.
struct Shown<'a> {
    provider: &'static str,
    state: &'a SharedState,
    step: OnceLock<Step>,
}

impl Shown<'_> {
    fn show(&self, step: Step, signs: &SignsOfLife) {
        signs.tell(match &step.code {
            Some(code) => format!("Enter {code} in the browser"),
            None => "Go on in the browser".into(),
        });
        self.step.get_or_init(|| step.clone());
        self.state
            .change(|state| drop(state.sign_ins.insert(self.provider, step)));
    }
}

impl Drop for Shown<'_> {
    fn drop(&mut self) {
        self.state.change(|state| {
            // It may be the one of a sign-in that was started after this one.
            if state.sign_ins.get(self.provider) == self.step.get() {
                state.sign_ins.remove(self.provider);
            }
        });
    }
}
