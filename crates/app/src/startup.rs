//! What is done and checked when the app starts.
//!
//! Each of these is a [`Process`] like any other. They run at the same time once the window is there, and none needs another
//! one. A new one is written here and added to [`all`].

use std::{path::PathBuf, sync::Arc, time::Duration};

use async_trait::async_trait;

use crate::{
    models::{Accounts, FollowUsage, Offer, Offers, PickedModel},
    platform::KeyStore,
    processes::{Process, SignsOfLife},
    projects::Projects,
    saved::Saved,
    settings::Settings,
    threads::blocking,
    updates::LookForUpdates,
    RustyApp,
};

/// The user may be asked to unlock the keys first.
const WHILE_THE_USER_IS_ASKED: Duration = Duration::from_secs(60);

/// Everything to start. `folder` is opened instead of the last project.
pub fn all(
    app: &RustyApp,
    keys: Arc<dyn KeyStore>,
    folder: Option<PathBuf>,
) -> Vec<Arc<dyn Process>> {
    vec![
        Arc::new(OpenProject {
            folder: folder.or_else(|| last_project(app)),
            projects: app.projects.clone(),
        }),
        Arc::new(TryKeyStore(keys)),
        Arc::new(ReachProviders {
            settings: app.settings.clone(),
            accounts: app.accounts.clone(),
        }),
        Arc::new(FollowUsage(app.usages.clone())),
        Arc::new(LookForUpdates(app.updates.clone())),
    ]
}

fn last_project(app: &RustyApp) -> Option<PathBuf> {
    let wanted = app.settings.now().startup.open_last_project;
    let folders = app.memory.now().folders;
    folders.into_iter().next().filter(|_| wanted)
}

/// Opens a project, if there is one to open.
struct OpenProject {
    folder: Option<PathBuf>,
    projects: Arc<dyn Projects>,
}

#[async_trait]
impl Process for OpenProject {
    fn name(&self) -> &'static str {
        "Last project"
    }

    /// The user's shell is asked where programs are.
    fn patience(&self) -> Option<Duration> {
        Some(Duration::from_secs(30))
    }

    async fn run(&self, _: SignsOfLife) -> Result<(), String> {
        match &self.folder {
            Some(folder) => self.projects.open(folder.clone()).await,
            None => Ok(()),
        }
    }
}

/// Makes sure that keys can be kept.
struct TryKeyStore(Arc<dyn KeyStore>);

#[async_trait]
impl Process for TryKeyStore {
    fn name(&self) -> &'static str {
        "Key store"
    }

    fn patience(&self) -> Option<Duration> {
        Some(WHILE_THE_USER_IS_ASKED)
    }

    async fn run(&self, _: SignsOfLife) -> Result<(), String> {
        let store = self.0.clone();
        blocking(move || store.check()).await
    }
}

/// Looks who is signed in with every provider, which also asks for their models. It fails when the usual model cannot be
/// reached. Asking for models costs nothing.
pub struct ReachProviders {
    pub settings: Arc<dyn Saved<Settings>>,
    pub accounts: Accounts,
}

#[async_trait]
impl Process for ReachProviders {
    fn name(&self) -> &'static str {
        "Providers"
    }

    fn patience(&self) -> Option<Duration> {
        Some(WHILE_THE_USER_IS_ASKED)
    }

    async fn run(&self, _: SignsOfLife) -> Result<(), String> {
        let Offers { models, state, .. } = &self.accounts.offers;
        for provider in models.providers() {
            // It tells everyone what it found. A problem of one that is not used does not matter here.
            drop(self.accounts.check(&provider).await);
        }
        let Some(PickedModel::One(model)) = self.settings.now().model else {
            return Ok(());
        };
        let provider = models.provider(&model.provider)?;
        let mut changes = state.changes();
        let known = changes.wait_for(|now| now.offers.get(&provider.name) != Some(&Offer::Asking));
        let known = known.await.map_err(|why| why.to_string())?;
        match known.offers.get(&provider.name) {
            Some(Offer::Problem(why)) => Err(format!("{}: {why}", provider.label)),
            Some(_) => Ok(()),
            None => Err(format!("{}: You are not signed in.", provider.label)),
        }
    }
}
