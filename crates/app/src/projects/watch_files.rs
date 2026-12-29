//! Notices when files of the project change, whoever does it: the agent, Git, or another program.

use std::{sync::Arc, time::Duration};

use async_trait::async_trait;

use crate::{
    files::{Documents, Heard, Watcher},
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
