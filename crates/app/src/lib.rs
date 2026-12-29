//! What Rusty can do, without a window.
//!
//! # Where things are
//! - [`projects`]: opening a folder.
//! - [`chats`]: the conversations of a project, and the agent at work.
//! - [`files`]: the files of a project, to look at them.
//! - [`models`]: providers, their models, and the user's keys.
//! - [`settings`] and [`memory`]: what the user chose, and what the app remembers. [`saved`] keeps both in files.
//! - [`processes`]: work in the background. [`startup`] is what starts with the app.
//! - [`state`]: what is selected now, for every part to read and change.
//! - [`programs`]: programs of others that are downloaded when the user agrees.
//! - [`platform`]: what each system has to offer.
//!
//! [`RustyApp`] is all of it. The window sees only the interfaces in it, and [`RustyApp::start`] is the only place that picks
//! what stands behind them. `ARCHITECTURE.md` says why.

pub mod chats;
pub mod files;
pub mod memory;
pub mod models;
pub mod platform;
pub mod processes;
pub mod programs;
pub mod projects;
pub mod saved;
pub mod settings;
pub mod startup;
pub mod state;
#[cfg(test)]
mod tests;
mod threads;

use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use rusty_core::models::Http;

use self::{
    memory::Memory,
    models::{Accounts, ConnectedModels, Models},
    platform::Platform,
    processes::{Process, Processes},
    programs::ProgramsOnDisk,
    projects::{OpenedProjects, Projects},
    saved::{JsonFile, Saved},
    settings::Settings,
    state::SharedState,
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
    /// The folder that is open.
    pub projects: Arc<dyn Projects>,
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
        let data = platform
            .data_folder()
            .ok_or("This user has no folder for settings.")?;
        let mut saved = SavedFiles::open(&data);
        let models = Arc::new(connect(platform.as_ref(), &data, threads, &mut saved)?);
        let processes = Processes::new(threads.clone());
        let state = SharedState::default();
        let accounts = Accounts::new(
            models.clone(),
            processes.clone(),
            state.clone(),
            threads.clone(),
        );
        let projects = OpenedProjects::new(
            models.clone(),
            platform.clone(),
            saved.memory.clone(),
            processes.clone(),
            state.clone(),
        );
        let projects: Arc<dyn Projects> = Arc::new(projects);
        let startup = startup::all(&startup::Needs {
            settings: saved.settings.clone(),
            memory: saved.memory.clone(),
            models: models.clone(),
            projects: projects.clone(),
            keys: platform.key_store(),
            folder,
        });
        Ok(Self {
            settings: saved.settings,
            memory: saved.memory,
            state,
            accounts,
            models,
            projects,
            processes,
            startup,
            problems: saved.problems,
        })
    }

    /// Starts what is done and checked at the beginning, while the user can already work.
    pub fn begin(&self) {
        for process in &self.startup {
            self.processes.start(process.clone());
        }
    }
}

/// The files of the app itself.
struct SavedFiles {
    settings: Arc<dyn Saved<Settings>>,
    memory: Arc<dyn Saved<Memory>>,
    /// What is wrong with them, for the user.
    problems: Vec<String>,
}

impl SavedFiles {
    fn open(folder: &Path) -> Self {
        let (settings, damaged_settings) = JsonFile::open(folder.join("settings.json"));
        let (memory, damaged_memory) = JsonFile::open(folder.join("memory.json"));
        let problems = damaged_settings.into_iter().chain(damaged_memory);
        Self {
            settings: Arc::new(settings),
            memory: Arc::new(memory),
            problems: problems.collect(),
        }
    }
}

fn connect(
    platform: &dyn Platform,
    data: &Path,
    threads: &Threads,
    saved: &mut SavedFiles,
) -> Result<ConnectedModels, String> {
    let network = Http::new().map_err(|why| format!("There is no network: {why:?}"))?;
    let company = saved.settings.now().providers.company_github;
    let (models, wrong_address) = ConnectedModels::new(
        Arc::new(network),
        platform,
        Arc::new(ProgramsOnDisk(data.join("programs"))),
        threads.clone(),
        &company,
    )?;
    saved.problems.extend(wrong_address);
    Ok(models)
}
