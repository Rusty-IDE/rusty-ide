//! Opening a folder as a project.
//!
//! `open.rs` puts the core together for a folder, and `rusty_folder.rs` takes care of its folder `.rusty`.
//!
//! # State it owns
//! Which project is open. The rest of the app follows it.
//!
//! # Why it is built this way
//! The window does not hold the open project itself, because it is not the only one that opens one: the startup does, too.

mod open;
mod rusty_folder;

use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use async_trait::async_trait;
use tokio::sync::{watch, Mutex};

use crate::{
    chats::Chats, memory::Memory, models::ConnectedModels, platform::Platform, saved::Saved,
    threads::blocking,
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
}

impl Project {
    /// A folder with its chats.
    pub fn new(folder: PathBuf, chats: Arc<dyn Chats>) -> Self {
        Self { folder, chats }
    }

    /// Where it is.
    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// Its chats.
    pub fn chats(&self) -> &Arc<dyn Chats> {
        &self.chats
    }
}

/// The real one, with a core for each project.
pub struct OpenedProjects {
    models: Arc<ConnectedModels>,
    platform: Arc<dyn Platform>,
    memory: Arc<dyn Saved<Memory>>,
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
    ) -> Self {
        Self {
            models,
            platform,
            memory,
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
        let opened = blocking({
            let folder = folder.clone();
            move || open::project(folder, &models, platform.as_ref())
        });
        match self.models.threads.run(opened).await {
            Ok(project) => {
                self.place.send_replace(Place::Project(project.into()));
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
