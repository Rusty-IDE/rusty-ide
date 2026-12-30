//! Opening a folder as a project.
//!
//! `open.rs` puts the core together for a folder, and `rusty_folder.rs` takes care of its folder `.rusty`.
//! `watch_files.rs` notices when its files change.
//!
//! # State it owns
//! Which project is open. The rest of the app follows it.
//!
//! # Why it is built this way
//! The window does not hold the open project itself, because it is not the only one that opens one: the startup does, too.

mod open;
mod rusty_folder;
pub mod watch_files;

use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use async_trait::async_trait;
use tokio::sync::{broadcast, watch, Mutex};

use self::watch_files::WatchFiles;
use crate::{
    analysis::{AnalyseCode, Analyses, CodeAnalysis, FollowCode, Pasts},
    changes::Changes,
    chats::Chats,
    files::{Changed, Documents, Files, SystemWatcher},
    git::{FindRepositories, FollowRepositories, Git, Repositories},
    library::{Library, ReadLibrary},
    mcp::McpServers,
    memory::Memory,
    models::ConnectedModels,
    platform::Platform,
    processes::Processes,
    runs::Runs,
    saved::Saved,
    search::Search,
    settings::Settings,
    specs::Specs,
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
    parts: Parts,
    /// Tells what changed on the disk.
    disk: broadcast::Sender<Changed>,
}

/// What can be done in a project.
#[derive(Clone)]
pub struct Parts {
    pub chats: Arc<dyn Chats>,
    /// What the agent did in them.
    pub runs: Arc<dyn Runs>,
    pub files: Arc<dyn Files>,
    /// Finds files and lines.
    pub search: Search,
    /// What the agent changed in the chats.
    pub changes: Arc<dyn Changes>,
    /// The skills and workflows.
    pub library: Library,
    pub git: Arc<dyn Git>,
    /// What changes are for, before they are built.
    pub specs: Specs,
    /// They give the agent more tools.
    pub mcp: Arc<dyn McpServers>,
    /// Knows the repositories and what is in them.
    pub code: Arc<CodeAnalysis>,
}

impl Project {
    /// Its repositories are not known yet.
    pub fn new(folder: PathBuf, parts: Parts) -> Self {
        Self {
            folder,
            parts,
            disk: broadcast::Sender::new(WAITING_CHANGES),
        }
    }

    /// Where it is.
    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// Its chats.
    pub fn chats(&self) -> &Arc<dyn Chats> {
        &self.parts.chats
    }

    /// What the agent did in its chats.
    pub fn runs(&self) -> &Arc<dyn Runs> {
        &self.parts.runs
    }

    /// Its files.
    pub fn files(&self) -> &Arc<dyn Files> {
        &self.parts.files
    }

    /// Finds files and lines in it.
    pub fn search(&self) -> &Search {
        &self.parts.search
    }

    /// What the agent changed in its chats.
    pub fn changes(&self) -> &Arc<dyn Changes> {
        &self.parts.changes
    }

    /// Its skills and workflows.
    pub fn library(&self) -> &Library {
        &self.parts.library
    }

    /// Tells which files changed, whoever did it. Whoever missed something has to look at everything again.
    pub fn disk(&self) -> broadcast::Receiver<Changed> {
        self.disk.subscribe()
    }

    /// Its Git repositories. More may come while the process that looks for them works.
    pub fn repositories(&self) -> &Repositories {
        &self.parts.code.repositories
    }

    /// How good the code of its repositories is. More may come while the process that analyses them works.
    pub fn analyses(&self) -> &Analyses {
        self.parts.code.analyses()
    }

    /// How good the code was, for the repositories where the user wanted to see it.
    pub fn pasts(&self) -> &Pasts {
        self.parts.code.pasts()
    }

    /// Analyses its repositories.
    pub fn code(&self) -> &Arc<CodeAnalysis> {
        &self.parts.code
    }

    /// The servers that give the agent more tools here.
    pub fn mcp(&self) -> &Arc<dyn McpServers> {
        &self.parts.mcp
    }

    /// What changes are for, before they are built.
    pub fn specs(&self) -> &Specs {
        &self.parts.specs
    }

    /// Works with its repositories.
    pub fn git(&self) -> &Arc<dyn Git> {
        &self.parts.git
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
        self.needs.processes.start(Arc::new(FollowRepositories {
            project: project.clone(),
            state: self.needs.state.clone(),
            watcher: Arc::new(SystemWatcher),
        }));
        self.follow_code(project.clone());
        self.needs.processes.start(Arc::new(FindRepositories {
            project,
            state: self.needs.state.clone(),
        }));
    }

    fn follow_code(&self, project: Arc<Project>) {
        let analyse = Arc::new(AnalyseCode {
            project: project.clone(),
            state: self.needs.state.clone(),
        });
        // Nothing waits for it yet, but this ends the one of the project before.
        self.needs.processes.start(analyse.clone());
        self.needs.processes.start(Arc::new(FollowCode {
            analyse,
            project,
            processes: self.needs.processes.clone(),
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
