//! Opening a folder as a project.
//!
//! `open.rs` puts the core together for a folder, `rusty_folder.rs` takes care of its folder `.rusty`, and `repositories.rs`
//! looks for Git repositories in it.
//!
//! # State it owns
//! Which project is open. The rest of the app follows it.
//!
//! # Why it is built this way
//! The window does not hold the open project itself, because it is not the only one that opens one: the startup does, too.

mod open;
pub mod repositories;
mod rusty_folder;

use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use async_trait::async_trait;
use tokio::sync::{watch, Mutex};

use self::repositories::FindRepositories;
use crate::{
    changes::Changes, chats::Chats, files::Files, memory::Memory, models::ConnectedModels,
    platform::Platform, processes::Processes, saved::Saved, state::SharedState, threads::blocking,
};

/// Opens projects. One is open at a time.
#[async_trait]
pub trait Projects: Send + Sync {
    /// Tells which project is open.
    fn place(&self) -> watch::Receiver<Place>;

    /// Opens a folder, in place of the project that is open. When that does not work, the old one stays. The error is for the
    /// user.
    async fn open(&self, folder: PathBuf) -> Result<(), String>;
}

/// Where the user is.
#[derive(Clone, Default)]
pub enum Place {
    /// No project is open.
    #[default]
    Nowhere,
    /// This folder is being opened.
    Opening(PathBuf),
    Project(Arc<Project>),
}

/// An open folder.
pub struct Project {
    folder: PathBuf,
    chats: Arc<dyn Chats>,
    files: Arc<dyn Files>,
    changes: Arc<dyn Changes>,
    /// The folders with a Git repository, as far as they are found.
    repositories: watch::Sender<Vec<PathBuf>>,
}

impl Project {
    /// A folder with its chats and files, and the changes of the chats.
    pub fn new(
        folder: PathBuf,
        chats: Arc<dyn Chats>,
        files: Arc<dyn Files>,
        changes: Arc<dyn Changes>,
    ) -> Self {
        Self {
            folder,
            chats,
            files,
            changes,
            repositories: watch::Sender::default(),
        }
    }

    /// Where it is.
    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// Its chats.
    pub fn chats(&self) -> &Arc<dyn Chats> {
        &self.chats
    }

    /// Its files.
    pub fn files(&self) -> &Arc<dyn Files> {
        &self.files
    }

    /// What the agent changed in its chats.
    pub fn changes(&self) -> &Arc<dyn Changes> {
        &self.changes
    }

    /// Its Git repositories. More may come while the process that looks for them works.
    pub fn repositories(&self) -> watch::Receiver<Vec<PathBuf>> {
        self.repositories.subscribe()
    }
}

/// The real one, with a core for each project.
pub struct OpenedProjects {
    models: Arc<ConnectedModels>,
    platform: Arc<dyn Platform>,
    memory: Arc<dyn Saved<Memory>>,
    processes: Processes,
    state: SharedState,
    place: watch::Sender<Place>,
    /// One folder after the other. The last one stays.
    opening: Mutex<()>,
}

impl OpenedProjects {
    /// Nothing is open yet.
    pub fn new(
        models: Arc<ConnectedModels>,
        platform: Arc<dyn Platform>,
        memory: Arc<dyn Saved<Memory>>,
        processes: Processes,
        state: SharedState,
    ) -> Self {
        Self {
            models,
            platform,
            memory,
            processes,
            state,
            place: watch::Sender::default(),
            opening: Mutex::default(),
        }
    }
}

#[async_trait]
impl Projects for OpenedProjects {
    fn place(&self) -> watch::Receiver<Place> {
        self.place.subscribe()
    }

    async fn open(&self, folder: PathBuf) -> Result<(), String> {
        let _one_at_a_time = self.opening.lock().await;
        // The same folder has one name, however the user got there.
        let folder = folder.canonicalize().unwrap_or(folder);
        if matches!(&*self.place.borrow(), Place::Project(open) if open.folder() == folder) {
            return Ok(());
        }
        let before = self.place.send_replace(Place::Opening(folder.clone()));
        let (models, platform) = (self.models.clone(), self.platform.clone());
        let state = self.state.clone();
        let opened = blocking({
            let folder = folder.clone();
            move || open::project(folder, &models, platform.as_ref(), state)
        });
        match self.models.threads.run(opened).await {
            Ok(project) => {
                let project = Arc::new(project);
                // They were of the project before.
                self.state.change(|state| {
                    state.repository = None;
                    state.changes.clear();
                    state.undone.clear();
                });
                self.place.send_replace(Place::Project(project.clone()));
                self.processes.start(Arc::new(FindRepositories {
                    project,
                    state: self.state.clone(),
                }));
                let edit = Box::new(|memory: &mut Memory| memory.opened(&folder));
                self.memory.change(edit)
            }
            Err(why) => {
                self.place.send_replace(before);
                Err(why)
            }
        }
    }
}
