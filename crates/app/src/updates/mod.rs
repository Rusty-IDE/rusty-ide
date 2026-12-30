//! New versions of Rusty itself.
//!
//! # What it does
//! Looks once a day whether there is a newer version, and tells everyone in the [state](crate::state). When the user wants it,
//! [`Updates::get`] downloads it, and [`Updates::install`] puts it in the place of the app. `list.rs` reads what was published.
//!
//! # Why it is built this way
//! - Nothing is downloaded or replaced unless the user says so.
//! - The list of what was published is signed, and nothing in it is believed before the signature is checked. It has the version
//!   and the checksum of each file. So nobody can send another file, and nobody can call an old version a new one.
//! - The key is given to the build of a release. A build at home has none and does not look, so nothing replaces it.
//!
//! # Known weaknesses
//! Who has the secret key can publish anything. When it is lost, the user has to download the next version by hand.

mod list;
#[cfg(test)]
mod tests;

use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use async_trait::async_trait;
use jiff::{SignedDuration, Timestamp};
use tokio::{fs, time::sleep};

use crate::{
    download::{not_saved, to_file, Download},
    processes::{Process, Processes, SignsOfLife},
    saved::Saved,
    settings::Settings,
    state::SharedState,
    threads::blocking,
    Threads,
};

/// This version.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

const EVERY: SignedDuration = SignedDuration::from_hours(24);

/// How often the time is looked at. Counting alone would stand still while the computer sleeps.
const LOOK_AT_THE_TIME: Duration = Duration::from_secs(10 * 60);

/// Puts a new version in the place of the app, in the way of the system.
pub trait Installer: Send + Sync {
    /// How the list calls the file for this system.
    fn system(&self) -> &'static str;

    /// Replaces the app that runs with the one in this file. When it does not work, the app is as before, and the error is for the
    /// user. It blocks the thread.
    fn install(&self, file: &Path) -> Result<(), String>;
}

/// Where new versions are published.
#[derive(Debug, Clone)]
pub struct Source {
    /// The folder with the list and the files.
    pub address: String,
    /// Checks the signature of the list, in the form of `minisign`.
    pub key: String,
}

impl Source {
    /// The one that this build was made with, if any.
    pub fn of_this_build() -> Option<Self> {
        const OURS: &str = "https://github.com/Rusty-IDE/rusty-ide/releases/latest/download";
        Some(Self {
            address: option_env!("RUSTY_UPDATE_ADDRESS").unwrap_or(OURS).into(),
            key: option_env!("RUSTY_UPDATE_KEY")?.into(),
        })
    }
}

/// A newer version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Update {
    pub version: String,
    /// What is new in it, for the user.
    pub changes: String,
    pub stage: Stage,
    pub(crate) file: Download,
}

impl Update {
    /// For the tests of the window. It cannot be downloaded.
    pub fn made_up(version: &str, changes: &str) -> Self {
        let file = Download {
            address: String::new(),
            checksum: String::new(),
            size: 0,
        };
        Self {
            version: version.into(),
            changes: changes.into(),
            stage: Stage::Offered,
            file,
        }
    }
}

/// How far an [`Update`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    Offered,
    Downloading,
    /// It is here, and is installed when Rusty starts again.
    Ready,
}

/// See the module. Cheap to share.
#[derive(Clone)]
pub struct Updates {
    pub source: Option<Source>,
    pub installer: Arc<dyn Installer>,
    pub settings: Arc<dyn Saved<Settings>>,
    pub state: SharedState,
    pub processes: Processes,
    pub threads: Threads,
    /// Where the new version is until it is installed.
    pub file: PathBuf,
}

impl Updates {
    /// Whether there is a newer version. Then it is in the state. The error is for the user.
    pub async fn look(&self) -> Result<bool, String> {
        let Some(source) = self.source.clone() else {
            return Err("This Rusty was built at home, so it does not update itself.".into());
        };
        let system = self.installer.system();
        let found = self
            .threads
            .run(async move { list::newer(&source, system).await });
        let found = found.await?;
        let is_there = found.is_some();
        self.state.change(|state| {
            let known = state.update.as_ref().map(|known| &known.version);
            // It may be downloaded already.
            if known != found.as_ref().map(|found| &found.version) {
                state.update = found;
            }
        });
        Ok(is_there)
    }

    /// Downloads the new version. Only after the user agreed.
    pub fn get(&self) {
        self.processes.start(Arc::new(GetUpdate(self.clone())));
    }

    /// Replaces the app with what was downloaded. It has to be started again then. The error is for the user.
    pub async fn install(&self) -> Result<(), String> {
        let (installer, file) = (self.installer.clone(), self.file.clone());
        let install = blocking(move || {
            installer.install(&file)?;
            // It is replaced by the next one otherwise.
            drop(std::fs::remove_file(file));
            Ok(())
        });
        self.threads.run(install).await
    }

    fn set_stage(&self, stage: Stage) {
        self.state.change(|state| {
            if let Some(update) = &mut state.update {
                update.stage = stage;
            }
        });
    }
}

/// Looks for a newer version now, and then once a day.
pub struct LookForUpdates(pub Updates);

#[async_trait]
impl Process for LookForUpdates {
    fn name(&self) -> &'static str {
        "New versions"
    }

    fn patience(&self) -> Option<Duration> {
        None
    }

    async fn run(&self, signs: SignsOfLife) -> Result<(), String> {
        while self.0.source.is_some() {
            if self.0.settings.now().startup.look_for_updates {
                // Without a network this is no problem of the user. The next time is soon enough.
                signs.tell(match self.0.look().await {
                    Ok(true) => "There is a new one".into(),
                    Ok(false) => "You have the newest one".into(),
                    Err(why) => why,
                });
            }
            let next = Timestamp::now() + EVERY;
            while Timestamp::now() < next {
                sleep(LOOK_AT_THE_TIME).await;
            }
        }
        Ok(())
    }
}

/// Downloads the new version that the state has.
struct GetUpdate(Updates);

#[async_trait]
impl Process for GetUpdate {
    fn name(&self) -> &'static str {
        "Update"
    }

    fn patience(&self) -> Option<Duration> {
        Some(Duration::from_secs(60))
    }

    async fn run(&self, signs: SignsOfLife) -> Result<(), String> {
        let updates = &self.0;
        let Some(update) = updates.state.now().update else {
            return Ok(());
        };
        updates.set_stage(Stage::Downloading);
        let _offered_again = OfferAgain(updates);
        if let Some(folder) = updates.file.parent() {
            fs::create_dir_all(folder).await.map_err(not_saved)?;
        }
        to_file(&update.file, &updates.file, &signs).await?;
        updates.state.change(|state| {
            state.restart_to_update = true;
            if let Some(update) = &mut state.update {
                update.stage = Stage::Ready;
            }
        });
        Ok(())
    }
}

/// The user can try again after a download broke off or was stopped.
struct OfferAgain<'a>(&'a Updates);

impl Drop for OfferAgain<'_> {
    fn drop(&mut self) {
        let now = self.0.state.now().update.map(|update| update.stage);
        if now == Some(Stage::Downloading) {
            self.0.set_stage(Stage::Offered);
        }
    }
}
