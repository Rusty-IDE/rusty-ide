//! Notices when files of the project change, whoever does it: the agent, Git, or another program.

use std::{sync::Arc, time::Duration};

use async_trait::async_trait;
use tokio::sync::broadcast::{self, error::RecvError};

use crate::{
    files::{Changed, Documents, Heard, Watcher},
    processes::{Process, SignsOfLife},
};

use super::Project;

/// The process. It tells the open documents and the project.
pub struct WatchFiles {
    pub project: Arc<Project>,
    pub documents: Documents,
    pub watcher: Arc<dyn Watcher>,
}

#[async_trait]
impl Process for WatchFiles {
    fn name(&self) -> &'static str {
        "Changed files"
    }

    /// It only waits for something to happen.
    fn patience(&self) -> Option<Duration> {
        None
    }

    async fn run(&self, _: SignsOfLife) -> Result<(), String> {
        let heard = Heard::default();
        let _watches = self.watcher.watch(&self.project.folder, heard.tell())?;
        loop {
            let changed = heard.next().await;
            self.documents.look(&changed);
            // Perhaps nobody shows the files now.
            self.project.disk.send(changed).ok();
        }
    }
}

/// What changed next in a project. When some of it was missed, it may be anything.
pub async fn next_change(disk: &mut broadcast::Receiver<Changed>) -> Result<Changed, String> {
    match disk.recv().await {
        Ok(changed) => Ok(changed),
        Err(RecvError::Lagged(_)) => Ok(Changed::Anything),
        Err(RecvError::Closed) => Err("The project is closed.".into()),
    }
}
