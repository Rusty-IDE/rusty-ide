//! Analyses every repository that waits for it.

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use async_trait::async_trait;
use tokio::sync::Mutex;

use crate::{
    processes::{Process, SignsOfLife},
    projects::Project,
    state::SharedState,
    threads::blocking,
};

use super::{
    analyser::{Analyser, PATIENCE},
    keep::Kept,
    Analysis,
};

/// How the user sees the process.
pub const ANALYSIS: &str = "Code analysis";

/// The process. It ends when none waits any more.
pub struct AnalyseCode {
    project: Arc<Project>,
    state: SharedState,
    /// `None` when the user has no folder for that. Then every start begins from nothing.
    kept: Option<Kept>,
    analysers: Mutex<BTreeMap<PathBuf, Arc<Analyser>>>,
}

impl AnalyseCode {
    /// `data` is the folder of the app.
    pub fn new(project: Arc<Project>, state: SharedState, data: Option<&Path>) -> Self {
        Self {
            project,
            state,
            kept: data.map(|data| Kept(data.join("analyses"))),
            analysers: Mutex::default(),
        }
    }

    async fn analyse(&self, repository: &Path, signs: &SignsOfLife) -> Result<(), String> {
        let before = self.last(repository).await;
        let analyser = self.analyser(repository).await?;
        let new = Arc::new(analyser.analyse(before.clone(), signs).await?);
        self.project.analyses().tell(repository, new.clone());
        let Some(kept) = self.kept.clone().filter(|_| new != before) else {
            return Ok(());
        };
        let repository = repository.to_owned();
        blocking(move || kept.write(&repository, &new)).await
    }

    /// The user looks at this one, so it goes first.
    fn selected(&self) -> Option<PathBuf> {
        self.state.now().repository
    }

    /// The last analysis. One from the disk is shown at once, while the new one is made.
    async fn last(&self, repository: &Path) -> Arc<Analysis> {
        let analyses = self.project.analyses();
        if let Some(last) = analyses.of(repository) {
            return last;
        }
        let Some(kept) = self.kept.clone() else {
            return Arc::default();
        };
        let folder = repository.to_owned();
        let read = blocking(move || Ok(kept.read(&folder))).await;
        let Some(last) = read.ok().flatten().map(Arc::new) else {
            return Arc::default();
        };
        analyses.tell(repository, last.clone());
        last
    }

    async fn analyser(&self, repository: &Path) -> Result<Arc<Analyser>, String> {
        let known = self.project.repositories().now();
        let mut all = self.analysers.lock().await;
        all.retain(|folder, _| known.iter().any(|one| one.folder == *folder));
        if let Some(one) = all.get(repository) {
            return Ok(one.clone());
        }
        let new = Arc::new(Analyser::new(repository)?);
        all.insert(repository.into(), new.clone());
        Ok(new)
    }
}

#[async_trait]
impl Process for AnalyseCode {
    fn name(&self) -> &'static str {
        ANALYSIS
    }

    fn patience(&self) -> Option<Duration> {
        Some(PATIENCE)
    }

    /// What does not work in one repository holds up no other.
    async fn run(&self, signs: SignsOfLife) -> Result<(), String> {
        let analyses = self.project.analyses();
        let (mut failed, mut problems) = (Vec::new(), Vec::new());
        analyses.begin();
        while let Some((repository, more)) = analyses.next(self.selected().as_deref()) {
            let name = repository.file_name().unwrap_or_default().display();
            signs.tell(match more {
                0 => name.to_string(),
                _ => format!("{name}, and {more} more"),
            });
            if let Err(why) = self.analyse(&repository, &signs).await {
                problems.push(format!("{name}: {why}"));
                failed.push(repository);
            }
        }
        analyses.try_later(failed);
        signs.tell(match analyses.now().len() {
            1 => "1 repository".into(),
            all => format!("{all} repositories"),
        });
        if problems.is_empty() {
            Ok(())
        } else {
            Err(problems.join(" "))
        }
    }
}
