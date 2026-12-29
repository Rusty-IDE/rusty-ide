//! Keeps the shared state right about the skills and workflows of a project.

use std::{path::Path, sync::Arc, time::Duration};

use async_trait::async_trait;
use tokio::sync::broadcast::error::RecvError;

use crate::{
    files::Changed,
    processes::{Process, SignsOfLife},
    projects::Project,
    state::SharedState,
};

/// Where the files are. Beside them are the chats, which change all the time.
const PLACES: [&str; 3] = [
    ".rusty/skills",
    ".rusty/workflows",
    ".rusty/ways-of-working.md",
];

/// The process.
pub struct ReadLibrary {
    pub project: Arc<Project>,
    pub state: SharedState,
}

#[async_trait]
impl Process for ReadLibrary {
    fn name(&self) -> &'static str {
        "Skills and workflows"
    }

    /// It only waits for a file to change.
    fn patience(&self) -> Option<Duration> {
        None
    }

    async fn run(&self, _: SignsOfLife) -> Result<(), String> {
        let mut disk = self.project.disk();
        loop {
            let library = self.project.library();
            let skills = Arc::new(library.skills.list().await);
            let workflows = Arc::new(library.workflows.list().await);
            self.state.change(|state| {
                state.skills = skills;
                state.workflows = workflows;
            });
            loop {
                match disk.recv().await {
                    Ok(changed) if !is_in_library(&changed, self.project.folder()) => {}
                    Ok(_) | Err(RecvError::Lagged(_)) => break,
                    Err(RecvError::Closed) => return Ok(()),
                }
            }
        }
    }
}

fn is_in_library(changed: &Changed, project: &Path) -> bool {
    let mut places = PLACES.iter().map(|place| project.join(place));
    places.any(|place| changed.has(&place) || changed.is_below(&place))
}
