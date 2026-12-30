//! Analyses one repository: reads its files and its history, measures the files, and gives them scores.

use std::{path::Path, sync::Arc, time::Duration};

use rusty_code_health::{repository_health, RollupConfig};
use rusty_git_analysis::{
    GitAnalysis as _, GitAnalysisBuilder, GitAnalysisService, GitSnapshot, RepositoryCorrelation,
};
use rusty_repo_model::repository_intelligence::{
    RepositoryGraph as _, RepositoryGraphBuilder, RepositoryGraphService, RepositorySnapshot,
};
use tokio_util::sync::CancellationToken;

use crate::{processes::SignsOfLife, threads::blocking};

use super::{
    infrastructure::{self, Infrastructure},
    judge::Judge,
    languages,
    measure::{in_parallel, measure, Measured},
    rules::Rules,
    AnalysedFile, Analysis,
};

/// How long one part may take in a very large repository.
pub const PATIENCE: Duration = Duration::from_secs(300);

/// See the module. It remembers what it read, so the next time it looks only at what is different.
pub struct Analyser {
    files: RepositoryGraphService,
    history: GitAnalysisService,
}

/// Everything that was found out about a repository.
pub struct Known {
    pub analysis: Arc<Analysis>,
    /// Its files and what they import.
    pub snapshot: RepositorySnapshot,
    /// `None` when nothing was committed yet, for example.
    pub history: Option<Arc<GitSnapshot>>,
    pub rules: Rules,
    pub infrastructure: Infrastructure,
}

impl Known {
    /// How good these files are together. A long one counts more.
    pub fn average(&self, files: &[&AnalysedFile]) -> Option<f64> {
        let files: Vec<_> = files.iter().map(|file| file.for_numbers()).collect();
        repository_health(&files, &RollupConfig::default()).average
    }

    /// Gives scores to other texts of the files, as if everything else was as it is.
    pub fn judge(&self) -> Judge<'_> {
        let files: Vec<_> = self
            .analysis
            .files
            .iter()
            .filter(|file| file.runs_on.is_none())
            .filter_map(Measured::again)
            .collect();
        let history = self.history.as_ref().map(|history| &history.index);
        let limits = self.rules.limits();
        Judge::new(
            &files,
            &self.snapshot,
            history,
            limits,
            &self.infrastructure,
        )
    }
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
        for framework in rusty_frameworks::default_adapters() {
            files = files.framework_adapter(framework);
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
        rules: Rules,
        signs: &SignsOfLife,
    ) -> Result<Known, String> {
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
            let index = history.as_ref().map(|history| &history.index);
            let measured = measure(&files, &before, &stop);
            let (infrastructure, texts) = infrastructure::read(Path::new(&files.graph.id.0), &stop);
            let judge = Judge::new(&measured, &files, index, rules.limits(), &infrastructure);
            let more = in_parallel(&texts, &stop, |(path, text)| {
                judge.look_at_infrastructure(path, text)
            });
            let code = measured.into_iter().map(|file| judge.look_at(file));
            let mut all: Vec<_> = code.chain(more.into_iter().flatten()).collect();
            all.sort_unstable_by(|one, other| one.path.cmp(&other.path));
            let analysis = Analysis {
                files: all,
                without_history,
                without_rules: rules.problem.clone(),
                ..Analysis::default()
            };
            Ok(Known {
                analysis: Arc::new(analysis),
                snapshot: files,
                history,
                rules,
                infrastructure,
            })
        })
        .await
    }
}
