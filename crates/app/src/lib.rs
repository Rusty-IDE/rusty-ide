//! What Rusty can do, without a window.
//!
//! # Where things are
//! - [`projects`]: opening a folder.
//! - [`chats`]: the conversations of a project, and the agent at work.
//! - [`analysis`]: how good its code is.
//! - [`runs`]: what the agent did, step by step, and what it used.
//! - [`changes`]: what the agent changed, to keep or undo it.
//! - [`library`]: its skills and workflows.
//! - [`files`]: the files of a project, to look at them.
//! - [`search`]: finding files and lines in all of it.
//! - [`models`]: providers, their models, and the user's keys.
//! - [`intelligence`]: what small and special models do beside the one that answers.
//! - [`mcp`]: outside programs that give the agent more tools.
//! - [`web_search`]: the services that search the web.
//! - [`settings`] and [`memory`]: what the user chose, and what the app remembers. [`saved`] keeps both in files.
//! - [`processes`]: work in the background. [`startup`] is what starts with the app.
//! - [`mod@notifications`]: telling the user what happened in a chat while they do something else.
//! - [`state`]: what is selected now, for every part to read and change.
//! - [`programs`]: programs of others that are downloaded when the user agrees.
//! - [`mod@updates`]: new versions of Rusty itself.
//! - [`platform`]: what each system has to offer.
//!
//! [`RustyApp`] is all of it. The window sees only the interfaces in it, and [`RustyApp::start`] is the only place that picks
//! what stands behind them. `ARCHITECTURE.md` says why.

pub mod analysis;
pub mod changes;
pub mod chats;
mod download;
pub mod files;
pub mod git;
pub mod intelligence;
pub mod library;
pub mod mcp;
pub mod memory;
pub mod models;
pub mod notifications;
pub mod platform;
pub mod processes;
pub mod programs;
pub mod projects;
pub mod runs;
pub mod saved;
pub mod search;
pub mod settings;
pub mod specs;
pub mod startup;
pub mod state;
pub mod terminals;
#[cfg(test)]
mod tests;
mod threads;
pub mod updates;
pub mod web_search;

use std::{path::PathBuf, sync::Arc};

use rusty_core::models::Http;

use self::{
    files::{Documents, FilesOnDisk},
    memory::Memory,
    models::{Accounts, ConnectedModels, Models, Offers, Usages},
    notifications::Notifications,
    platform::Platform,
    processes::{Process, Processes},
    projects::{OpenedProjects, Projects},
    saved::{JsonFile, Saved},
    settings::Settings,
    state::SharedState,
    terminals::Terminals,
    updates::{Source, Updates},
    web_search::SearchKeys,
};

pub use self::threads::Threads;

/// Everything the window works with.
pub struct RustyApp {
    /// What the user chose.
    pub settings: Arc<dyn Saved<Settings>>,
    /// What the app remembers by itself.
    pub memory: Arc<dyn Saved<Memory>>,
    /// What is selected now.
    pub state: SharedState,
    /// The providers and their models.
    pub models: Arc<dyn Models>,
    /// Who is signed in, and signing in and out.
    pub accounts: Accounts,
    /// How much of the subscriptions is used.
    pub usages: Usages,
    /// The keys for searching the web.
    pub search_keys: SearchKeys,
    /// The folder that is open.
    pub projects: Arc<dyn Projects>,
    /// The files that are open for editing.
    pub documents: Documents,
    /// Starts terminals.
    pub terminals: Terminals,
    /// Tells the user what happened in a chat.
    pub notifications: Notifications,
    /// New versions of Rusty.
    pub updates: Updates,
    /// The work in the background.
    pub processes: Processes,
    /// Is started once the window is there, with [`RustyApp::begin`].
    pub startup: Vec<Arc<dyn Process>>,
    /// What the user should know, such as a damaged file.
    pub problems: Vec<String>,
}

impl RustyApp {
    /// Prepares everything the window cannot do without. It waits for nobody: that is for [`RustyApp::begin`].
    ///
    /// `folder` is opened instead of the last project. The error is for the user, because without these the app cannot start.
    pub fn start(
        platform: Arc<dyn Platform>,
        threads: &Threads,
        folder: Option<PathBuf>,
    ) -> Result<Self, String> {
        let mut saved = SavedFiles::open(platform.as_ref())?;
        let models = Arc::new(connect(platform.as_ref(), threads, &mut saved)?);
        let (processes, state) = (Processes::new(threads.clone()), SharedState::default());
        let offers = Offers {
            models: models.clone(),
            state: state.clone(),
            threads: threads.clone(),
        };
        let accounts = Accounts::new(offers, processes.clone());
        let documents = documents(platform.clone(), threads);
        let projects: Arc<dyn Projects> = Arc::new(OpenedProjects::new(projects::Needs {
            models: models.clone(),
            platform: platform.clone(),
            memory: saved.memory.clone(),
            settings: saved.settings.clone(),
            processes: processes.clone(),
            state: state.clone(),
            documents: documents.clone(),
        }));
        let mut app = Self {
            notifications: notifications(platform.as_ref(), &accounts, &saved),
            updates: updates(platform.as_ref(), &accounts, &saved, &processes),
            terminals: Terminals::new(platform.clone()),
            documents,
            settings: saved.settings,
            usages: Usages::new(&accounts.offers, saved.memory.clone()),
            memory: saved.memory,
            state,
            accounts,
            search_keys: SearchKeys::of(&models),
            models,
            projects,
            processes,
            startup: Vec::new(),
            problems: saved.problems,
        };
        app.startup = startup::all(&app, platform.key_store(), folder);
        Ok(app)
    }

    /// Starts what is done and checked at the beginning, while the user can already work.
    pub fn begin(&self) {
        for process in &self.startup {
            self.processes.start(process.clone());
        }
    }
}

fn updates(
    platform: &dyn Platform,
    accounts: &Accounts,
    saved: &SavedFiles,
    processes: &Processes,
) -> Updates {
    Updates {
        source: Source::of_this_build(),
        installer: platform.installer(),
        settings: saved.settings.clone(),
        state: accounts.offers.state.clone(),
        processes: processes.clone(),
        threads: accounts.offers.threads.clone(),
        file: saved.folder.join("update.tar.gz"),
    }
}

fn notifications(
    platform: &dyn Platform,
    accounts: &Accounts,
    saved: &SavedFiles,
) -> Notifications {
    Notifications {
        notifier: platform.notifier(),
        settings: saved.settings.clone(),
        state: accounts.offers.state.clone(),
        threads: accounts.offers.threads.clone(),
    }
}

fn documents(platform: Arc<dyn Platform>, threads: &Threads) -> Documents {
    let files = FilesOnDisk {
        threads: threads.clone(),
        platform,
    };
    Documents::new(Arc::new(files), threads.clone())
}

/// The files of the app itself.
struct SavedFiles {
    /// Where they are.
    folder: PathBuf,
    settings: Arc<dyn Saved<Settings>>,
    memory: Arc<dyn Saved<Memory>>,
    /// What is wrong with them, for the user.
    problems: Vec<String>,
}

impl SavedFiles {
    fn open(platform: &dyn Platform) -> Result<Self, String> {
        let folder = platform.data_folder();
        let folder = folder.ok_or("This user has no folder for settings.")?;
        let (settings, damaged_settings) = JsonFile::open(folder.join("settings.json"));
        let (memory, damaged_memory) = JsonFile::open(folder.join("memory.json"));
        let problems = damaged_settings.into_iter().chain(damaged_memory);
        Ok(Self {
            folder,
            settings: Arc::new(settings),
            memory: Arc::new(memory),
            problems: problems.collect(),
        })
    }
}

fn connect(
    platform: &dyn Platform,
    threads: &Threads,
    saved: &mut SavedFiles,
) -> Result<ConnectedModels, String> {
    let network = Http::new().map_err(|why| format!("There is no network: {why:?}"))?;
    let (models, wrong_address) = ConnectedModels::new(
        Arc::new(network),
        platform,
        &saved.folder,
        threads.clone(),
        saved.settings.clone(),
    )?;
    saved.problems.extend(wrong_address);
    Ok(models)
}
