//! What is done and checked when the app starts.
//!
//! Each of these is a [`Process`] like any other. They run at the same time once the window is there, and none needs another
//! one. A new one is written here and added to [`all`].

use std::{path::PathBuf, sync::Arc, time::Duration};

use async_trait::async_trait;

use crate::{
    memory::Memory,
    models::Models,
    platform::KeyStore,
    processes::{Process, SignsOfLife},
    projects::Projects,
    saved::Saved,
    settings::Settings,
    threads::blocking,
};

/// The user may be asked to unlock the keys first.
const WHILE_THE_USER_IS_ASKED: Duration = Duration::from_secs(60);

/// What the processes work with.
pub struct Needs {
    pub settings: Arc<dyn Saved<Settings>>,
    pub memory: Arc<dyn Saved<Memory>>,
    pub models: Arc<dyn Models>,
    pub projects: Arc<dyn Projects>,
    pub keys: Arc<dyn KeyStore>,
    /// Is opened instead of the last project.
    pub folder: Option<PathBuf>,
}

/// Everything to start.
pub fn all(needs: &Needs) -> Vec<Arc<dyn Process>> {
    vec![
        Arc::new(OpenProject {
            folder: needs.folder.clone().or_else(|| last_project(needs)),
            projects: needs.projects.clone(),
        }),
        Arc::new(TryKeyStore(needs.keys.clone())),
        Arc::new(ReachProvider {
            settings: needs.settings.clone(),
            models: needs.models.clone(),
        }),
    ]
}

fn last_project(needs: &Needs) -> Option<PathBuf> {
    let wanted = needs.settings.now().startup.open_last_project;
    let folders = needs.memory.now().folders;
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

/// Makes sure that the provider of the chosen model answers and knows the user. Asking for its models costs nothing.
struct ReachProvider {
    settings: Arc<dyn Saved<Settings>>,
    models: Arc<dyn Models>,
}

#[async_trait]
impl Process for ReachProvider {
    fn name(&self) -> &'static str {
        "Provider"
    }

    fn patience(&self) -> Option<Duration> {
        Some(WHILE_THE_USER_IS_ASKED)
    }

    async fn run(&self, _: SignsOfLife) -> Result<(), String> {
        let Some(model) = self.settings.now().model else {
            return Ok(());
        };
        let provider = self.models.provider(&model.provider)?;
        let answer = self.models.list(&provider).await;
        answer
            .map(drop)
            .map_err(|why| format!("{}: {why}", provider.label))
    }
}
