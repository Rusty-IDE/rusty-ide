//! Notices when files of the project change, whoever does it: the agent, Git, or another program.

use std::{
    mem::take,
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

use async_trait::async_trait;
use tokio::{sync::Notify, time::sleep};

use crate::{
    files::{Changed, Documents, Watcher},
    processes::{Process, SignsOfLife},
};

use super::Project;

/// Programs often change many files at once. They are told together.
const A_MOMENT: Duration = Duration::from_millis(100);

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
        let heard = Arc::new((Mutex::new(Changed::default()), Notify::new()));
        let hears = heard.clone();
        let tell = move |changed| {
            let (all, more) = &*hears;
            let mut all = all.lock().unwrap_or_else(PoisonError::into_inner);
            all.add(changed);
            more.notify_one();
        };
        let _watches = self.watcher.watch(&self.project.folder, Box::new(tell))?;
        let (all, more) = &*heard;
        loop {
            more.notified().await;
            sleep(A_MOMENT).await;
            let changed = take(&mut *all.lock().unwrap_or_else(PoisonError::into_inner));
            self.documents.look(&changed);
            // Perhaps nobody shows the files now.
            self.project.disk.send(changed).ok();
        }
    }
}
