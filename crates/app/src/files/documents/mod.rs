//! The files that are open for editing.
//!
//! An editor has an `Editing` (`editing.rs`). Behind it one worker for each file does the work (`worker.rs`).

mod editing;
mod typed;
mod worker;

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError, Weak},
};

use tokio::sync::Mutex as Turn;
use tokio_util::{sync::CancellationToken, task::TaskTracker};

use crate::Threads;

pub use self::editing::{Editing, Shown, State};
use self::{
    editing::{Document, Order},
    worker::Worker,
};
use super::{Changed, Files};

/// Opens files for editing. Two editors with the same file share it. Cheap to share.
#[derive(Clone)]
pub struct Documents {
    files: Arc<dyn Files>,
    threads: Threads,
    open: Arc<Mutex<HashMap<PathBuf, Open>>>,
    /// The app ends.
    end: CancellationToken,
    /// Knows when everything is saved.
    works: TaskTracker,
}

struct Open {
    document: Weak<Document>,
    /// A file that is opened again waits until it was saved the last time.
    turn: Arc<Turn<()>>,
}

impl Documents {
    pub fn new(files: Arc<dyn Files>, threads: Threads) -> Self {
        Self {
            files,
            threads,
            open: Arc::default(),
            end: CancellationToken::new(),
            works: TaskTracker::new(),
        }
    }

    /// Opens a file. Its text comes a little later.
    pub fn open(&self, path: PathBuf) -> Editing {
        let mut open = self.open.lock().unwrap_or_else(PoisonError::into_inner);
        let before = open.get(&path);
        if let Some(document) = before.and_then(|before| before.document.upgrade()) {
            return Editing::new(document);
        }
        let turn = before.map(|before| before.turn.clone()).unwrap_or_default();
        let (document, worker) = Worker::new(path.clone(), self.files.clone());
        let document = Arc::new(document);
        let one = Open {
            document: Arc::downgrade(&document),
            turn: turn.clone(),
        };
        open.insert(path, one);
        let end = self.end.clone();
        let work = async move {
            let _turn = turn.lock().await;
            worker.run(end).await;
        };
        drop(self.threads.start(self.works.track_future(work)));
        Editing::new(document)
    }

    /// Someone may have changed these files.
    pub fn look(&self, changed: &Changed) {
        for (document, _) in self.find(|path| changed.has(path)) {
            if let Some(document) = document.upgrade() {
                document.tell(Order::Look);
            }
        }
    }

    /// Saves everything now. The error is for the user.
    pub async fn settle_all(&self) -> Result<(), String> {
        self.settle_these(|_| true).await
    }

    /// Saves a file, or all in a folder, before it is moved. The error is for the user.
    pub async fn settle(&self, path: &Path) -> Result<(), String> {
        self.settle_these(|open| open.starts_with(path)).await
    }

    async fn settle_these(&self, wanted: impl Fn(&Path) -> bool) -> Result<(), String> {
        for (document, turn) in self.find(wanted) {
            let Some(document) = document.upgrade() else {
                // It was closed, and may still be saving.
                drop(turn.lock().await);
                continue;
            };
            if !document.settle().await {
                return Err(
                    "It has changes that are not saved. Open it, and decide about them first."
                        .into(),
                );
            }
        }
        Ok(())
    }

    /// Saves everything, because the app ends. Nothing is saved after this.
    pub async fn end(&self) {
        self.end.cancel();
        self.works.close();
        self.works.wait().await;
    }

    fn find(&self, wanted: impl Fn(&Path) -> bool) -> Vec<(Weak<Document>, Arc<Turn<()>>)> {
        let open = self.open.lock().unwrap_or_else(PoisonError::into_inner);
        let found = open.iter().filter(|(path, _)| wanted(path));
        let found = found.map(|(_, one)| (one.document.clone(), one.turn.clone()));
        found.collect()
    }
}
