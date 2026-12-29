//! Analyses one repository: reads its files and its history, measures the files, and gives them scores.

use std::{path::Path, sync::Arc, time::Duration};

use rusty_git_analysis::{
    GitAnalysis as _, GitAnalysisBuilder, GitAnalysisService, GitSnapshot, RepositoryCorrelation,
};
use rusty_repo_model::repository_intelligence::{
    RepositoryGraph as _, RepositoryGraphBuilder, RepositoryGraphService, RepositorySnapshot,
};
use tokio_util::sync::CancellationToken;

use crate::{processes::SignsOfLife, threads::blocking};

use super::{judge::judge, languages, measure::measure, Analysis};

/// How long one part may take in a very large repository.
pub const PATIENCE: Duration = Duration::from_secs(300);

/// See the module. It remembers what it read, so the next time it looks only at what is different.
pub struct Analyser {
    files: RepositoryGraphService,
    history: GitAnalysisService,
}

impl Analyser {
    /// Reads nothing yet.
    pub fn new(repository: &Path) -> Result<Self, String> {
        let files = RepositoryGraphBuilder::new(repository).map_err(|why| why.to_string())?;
        let mut files = files
            .manifest_adapters(languages::manifests())
            .source_extensions(languages::endings());
        for language in languages::imports() {
            let with = files.import_support(language);
            files = with.map_err(|why| why.to_string())?;
        }
        let history = GitAnalysisBuilder::for_repository(repository).build();
        Ok(Self {
            files: files.build(),
            history: history.map_err(|why| why.to_string())?,
        })
    }

    /// Takes what is the same from the analysis `before`. Work on other threads ends when this is no longer waited for.
    pub async fn analyse(
        &self,
        before: Arc<Analysis>,
        signs: &SignsOfLife,
    ) -> Result<Analysis, String> {
        let stop = CancellationToken::new();
        let _stops = stop.clone().drop_guard();
        let files = self.files.refresh(stop.clone()).await;
        let files = files.map_err(|why| why.to_string())?;
        signs.alive();
        let known = RepositoryCorrelation::from_snapshot(&files);
        let history = self.history.refresh(known, stop.clone()).await;
        signs.alive();
        let (history, without_history) = match history {
            Ok(history) => (Some(history), None),
            // Nothing was committed yet, for example. The code can still be measured.
            Err(why) => (None, Some(why.to_string())),
        };
        blocking(move || {
            let files = scores(&files, history.as_deref(), &before, &stop);
            Ok(Analysis {
                files,
                without_history,
                ..Analysis::default()
            })
        })
        .await
    }
}

fn scores(
    snapshot: &RepositorySnapshot,
    history: Option<&GitSnapshot>,
    before: &Analysis,
    stop: &CancellationToken,
) -> Vec<super::AnalysedFile> {
    let measured = measure(snapshot, before, stop);
    judge(measured, snapshot, history.map(|history| &history.index))
}
