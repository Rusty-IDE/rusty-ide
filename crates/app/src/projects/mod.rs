//! Opening a folder as a project.
//!
//! `open.rs` puts the core together for a folder, `rusty_folder.rs` takes care of its folder `.rusty`, and `repositories.rs`
//! looks for Git repositories in it. `watch_files.rs` notices when its files change.
//!
//! # State it owns
//! Which project is open. The rest of the app follows it.
//!
//! # Why it is built this way
//! The window does not hold the open project itself, because it is not the only one that opens one: the startup does, too.

mod open;
pub mod repositories;
mod rusty_folder;
pub mod watch_files;

use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use async_trait::async_trait;
use tokio::sync::{broadcast, watch, Mutex};

use self::{repositories::FindRepositories, watch_files::WatchFiles};
use crate::{
    changes::Changes,
    chats::Chats,
    files::{Changed, Documents, Files, SystemWatcher},
    library::{Library, ReadLibrary},
    memory::Memory,
    models::ConnectedModels,
    platform::Platform,
    processes::Processes,
    saved::Saved,
    settings::Settings,
    state::SharedState,
    threads::blocking,
};

/// How many changes of the disk may wait for the window.
const WAITING_CHANGES: usize = 64;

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
    library: Library,
    /// The folders with a Git repository, as far as they are found.
    repositories: watch::Sender<Vec<PathBuf>>,
    /// Tells what changed on the disk.
    disk: broadcast::Sender<Changed>,
}

impl Project {
    /// A folder with its chats and files, the changes of the chats, and its skills and workflows.
    pub fn new(
        folder: PathBuf,
        chats: Arc<dyn Chats>,
        files: Arc<dyn Files>,
        changes: Arc<dyn Changes>,
        library: Library,
    ) -> Self {
        Self {
            folder,
            chats,
            files,
            changes,
            library,
            repositories: watch::Sender::default(),
            disk: broadcast::Sender::new(WAITING_CHANGES),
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

    /// Its skills and workflows.
    pub fn library(&self) -> &Library {
        &self.library
    }

    /// Tells which files changed, whoever did it. Whoever missed something has to look at everything again.
    pub fn disk(&self) -> broadcast::Receiver<Changed> {
        self.disk.subscribe()
    }

    /// Its Git repositories. More may come while the process that looks for them works.
    pub fn repositories(&self) -> watch::Receiver<Vec<PathBuf>> {
        self.repositories.subscribe()
    }
}

/// The real one, with a core for each project.
pub struct OpenedProjects {
    needs: Needs,
    place: watch::Sender<Place>,
    /// One folder after the other. The last one stays.
    opening: Mutex<()>,
}

/// What an open project works with.
pub struct Needs {
    pub models: Arc<ConnectedModels>,
    pub platform: Arc<dyn Platform>,
    pub memory: Arc<dyn Saved<Memory>>,
    pub settings: Arc<dyn Saved<Settings>>,
    pub processes: Processes,
    pub state: SharedState,
    pub documents: Documents,
}

impl OpenedProjects {
    /// Nothing is open yet.
    pub fn new(needs: Needs) -> Self {
        Self {
            needs,
            place: watch::Sender::default(),
            opening: Mutex::default(),
        }
    }

    /// Starts the work in the background for a project, in place of that for the one before.
    fn begin(&self, project: Arc<Project>) {
        self.needs.processes.start(Arc::new(WatchFiles {
            project: project.clone(),
            documents: self.needs.documents.clone(),
            watcher: Arc::new(SystemWatcher),
        }));
        self.needs.processes.start(Arc::new(ReadLibrary {
            project: project.clone(),
            state: self.needs.state.clone(),
        }));
        self.needs.processes.start(Arc::new(FindRepositories {
            project,
            state: self.needs.state.clone(),
        }));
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
        let (models, platform) = (self.needs.models.clone(), self.needs.platform.clone());
        let (state, settings) = (self.needs.state.clone(), self.needs.settings.clone());
        let opened = blocking({
            let folder = folder.clone();
            move || open::project(folder, &models, platform, state, settings)
        });
        match self.needs.models.threads.run(opened).await {
            Ok(project) => {
                let project = Arc::new(project);
                // They were of the project before.
                self.needs.state.change(|state| {
                    state.repository = None;
                    state.changes.clear();
                    state.undone.clear();
                    state.skills = Arc::default();
                    state.workflows = Arc::default();
                });
                self.place.send_replace(Place::Project(project.clone()));
                self.begin(project);
                let edit = Box::new(|memory: &mut Memory| memory.opened(&folder));
                self.needs.memory.change(edit)
            }
            Err(why) => {
                self.place.send_replace(before);
                Err(why)
            }
        }
    }
}
