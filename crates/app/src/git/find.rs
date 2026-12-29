//! Looks for all repositories when a project is opened.

use std::{sync::Arc, time::Duration};

use async_trait::async_trait;

use crate::{
    processes::{Process, SignsOfLife},
    projects::Project,
    state::SharedState,
    threads::blocking,
};

use super::search;

/// The process. It selects the first one it finds, unless one of them is selected.
pub struct FindRepositories {
    pub project: Arc<Project>,
    pub state: SharedState,
}

#[async_trait]
impl Process for FindRepositories {
    fn name(&self) -> &'static str {
        "Git repositories"
    }

    /// For one folder. A disk in the network can be slow.
    fn patience(&self) -> Option<Duration> {
        Some(Duration::from_secs(30))
    }

    async fn run(&self, signs: SignsOfLife) -> Result<(), String> {
        let (all, folder) = (self.project.repositories(), self.project.folder());
        let tell = || signs.tell(format!("{} found", all.now().len()));
        if let Some(around) = search::around(folder) {
            all.add(around);
        }
        search::inside(folder, |found| {
            all.add(&found);
            tell();
        })
        .await?;
        let list = all.clone();
        blocking(move || {
            list.look_over();
            Ok(())
        })
        .await?;
        tell();
        all.select(&self.state);
        Ok(())
    }
}
