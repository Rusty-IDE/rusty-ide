//! Analyses a repository when somebody needs it: the process in the background, or the agent, who cannot wait for that one.

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::Arc,
};

use tokio::sync::Mutex;

use crate::{git::Repositories, processes::SignsOfLife, threads::blocking};

use super::{
    analyser::{Analyser, Known},
    keep::Kept,
    rules::Rules,
    Analyses, Analysis, Pasts,
};

/// See the module. A project has one, so nothing is analysed twice.
pub struct CodeAnalysis {
    project: PathBuf,
    /// Those that can be analysed. The processes that look for them fill the list.
    pub(crate) repositories: Repositories,
    analyses: Analyses,
    /// `None` when the user has no folder for that. Then every start begins from nothing.
    kept: Option<Kept>,
    kept_past: Option<Kept>,
    pasts: Pasts,
    analysers: Mutex<BTreeMap<PathBuf, Arc<Mutex<Analyser>>>>,
}

impl CodeAnalysis {
    /// `data` is the folder of the app.
    pub fn new(project: &Path, data: Option<&Path>) -> Self {
        Self {
            project: project.into(),
            repositories: Repositories::default(),
            analyses: Analyses::default(),
            kept: data.map(|data| Kept(data.join("analyses"))),
            kept_past: data.map(|data| Kept(data.join("past"))),
            pasts: Pasts::default(),
            analysers: Mutex::default(),
        }
    }

    /// The folder of the project.
    pub fn project(&self) -> &Path {
        &self.project
    }

    /// The last results.
    pub fn analyses(&self) -> &Analyses {
        &self.analyses
    }

    /// How good the code was, for the repositories where somebody asked.
    pub fn pasts(&self) -> &Pasts {
        &self.pasts
    }

    pub(super) fn kept_past(&self) -> Option<Kept> {
        self.kept_past.clone()
    }

    /// Everything about a repository as it is now. Only what changed since the last time is looked at. Whoever asks for the same
    /// one meanwhile waits.
    pub(super) async fn look_at(
        &self,
        repository: &Path,
        signs: &SignsOfLife,
    ) -> Result<Known, String> {
        let analyser = self.analyser(repository).await?;
        let analyser = analyser.lock().await;
        let before = self.last(repository).await;
        let (folder, project) = (repository.to_owned(), self.project.clone());
        let rules = blocking(move || Ok(Rules::read(&folder, &project))).await?;
        let known = analyser.analyse(before.clone(), rules, signs).await?;
        let new = known.analysis.clone();
        self.analyses.tell(repository, new.clone());
        if let Some(kept) = self.kept.clone().filter(|_| new != before) {
            let repository = repository.to_owned();
            blocking(move || kept.write(&repository, &*new)).await?;
        }
        Ok(known)
    }

    /// The last analysis. One from the disk is shown at once, while the new one is made.
    async fn last(&self, repository: &Path) -> Arc<Analysis> {
        if let Some(last) = self.analyses.of(repository) {
            return last;
        }
        let Some(kept) = self.kept.clone() else {
            return Arc::default();
        };
        let folder = repository.to_owned();
        let read = blocking(move || Ok(kept.read::<Analysis>(&folder))).await;
        let Some(last) = read.ok().flatten().filter(Analysis::is_understood) else {
            return Arc::default();
        };
        let last = Arc::new(last);
        self.analyses.tell(repository, last.clone());
        last
    }

    async fn analyser(&self, repository: &Path) -> Result<Arc<Mutex<Analyser>>, String> {
        let known = self.repositories.now();
        let mut all = self.analysers.lock().await;
        all.retain(|folder, _| known.iter().any(|one| one.folder == *folder));
        if let Some(one) = all.get(repository) {
            return Ok(one.clone());
        }
        let new = Arc::new(Mutex::new(Analyser::new(repository)?));
        all.insert(repository.into(), new.clone());
        Ok(new)
    }
}
