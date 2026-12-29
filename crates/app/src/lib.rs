//! What Rusty can do, without a window.
//!
//! # Where things are
//! - [`projects`]: opening a folder.
//! - [`chats`]: the conversations of a project, and the agent at work.
//! - [`models`]: providers, their models, and the user's keys.
//! - [`settings`] and [`memory`]: what the user chose, and what the app remembers. [`saved`] keeps both in files.
//! - [`startup`]: what is done and checked when the app starts.
//! - [`platform`]: what each system has to offer.
//!
//! [`RustyApp`] is all of it. The window sees only the interfaces in it, and [`RustyApp::start`] is the only place that picks
//! what stands behind them. `ARCHITECTURE.md` says why.

pub mod chats;
mod files;
pub mod memory;
pub mod models;
pub mod platform;
pub mod projects;
pub mod saved;
pub mod settings;
pub mod startup;
#[cfg(test)]
mod tests;
mod threads;

use std::{path::PathBuf, sync::Arc};

use rusty_core::models::Http;

use self::{
    memory::Memory,
    models::{ConnectedModels, Models},
    platform::Platform,
    projects::{OpenedProjects, Projects},
    saved::{JsonFile, Saved},
    settings::Settings,
    startup::Startup,
};

pub use self::threads::Threads;

/// Everything the window works with.
pub struct RustyApp {
    /// What the user chose.
    pub settings: Arc<dyn Saved<Settings>>,
    /// What the app remembers by itself.
    pub memory: Arc<dyn Saved<Memory>>,
    /// The providers and their models.
    pub models: Arc<dyn Models>,
    /// The folder that is open.
    pub projects: Arc<dyn Projects>,
    /// What is done once the window is there.
    pub startup: Startup,
    /// What the user should know, such as a damaged file.
    pub problems: Vec<String>,
}

impl RustyApp {
    /// Prepares everything the window cannot do without. It waits for nobody: that is for the steps of [`Startup`], which
    /// the window runs once it is there.
    ///
    /// `folder` is opened instead of the last project. The error is for the user, because without these the app cannot start.
    pub fn start(
        platform: Arc<dyn Platform>,
        threads: &Threads,
        folder: Option<PathBuf>,
    ) -> Result<Self, String> {
        let data = platform.data_folder();
        let data = data.ok_or("This user has no folder for settings.")?;
        let (settings, damaged_settings) = JsonFile::open(data.join("settings.json"));
        let (memory, damaged_memory) = JsonFile::open(data.join("memory.json"));
        let settings: Arc<dyn Saved<Settings>> = Arc::new(settings);
        let memory: Arc<dyn Saved<Memory>> = Arc::new(memory);

        let network = Http::new().map_err(|why| format!("There is no network: {why:?}"))?;
        let network = Arc::new(network);
        let models = ConnectedModels::new(network.clone(), platform.key_store(), threads.clone());
        let models = Arc::new(models);
        let projects = OpenedProjects::new(models.clone(), platform.clone(), memory.clone());
        let projects: Arc<dyn Projects> = Arc::new(projects);
        let steps = startup::steps::all(&startup::steps::Needs {
            settings: settings.clone(),
            memory: memory.clone(),
            models: models.clone(),
            projects: projects.clone(),
            keys: platform.key_store(),
            folder,
        });
        Ok(Self {
            settings,
            memory,
            models,
            projects,
            startup: Startup::new(steps, threads.clone()),
            problems: [damaged_settings, damaged_memory]
                .into_iter()
                .flatten()
                .collect(),
        })
    }
}
