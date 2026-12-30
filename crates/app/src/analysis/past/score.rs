//! Gives a commit its score.

use std::{collections::HashMap, path::Path, sync::Arc};

use rusty_code_analysis::metrics::{language_of, FileMetrics};
use rusty_code_health::{
    detect_file, duplication::DuplicateIndex, repository_health, score_file, trend::file_scores,
    DetectorConfig, FileContext, FileHealth, RollupConfig, ScoringConfig,
};
use rusty_repo_model::repository_intelligence::{ignored_directory, RootRelativePath};
use tokio_util::sync::CancellationToken;

use crate::{
    analysis::measure::{in_parallel, Measured, LONGEST},
    git::{Git, Moment, OldFile},
    threads::blocking,
};

use super::{PastScore, Scores};

/// So many files are read at once.
const AT_ONCE: usize = 200;

/// What was measured at the last commit, by the content and the path. Most files are the same at the next one.
pub type Known = HashMap<(String, String), Arc<Measured>>;

/// Everything that the score of a commit needs.
pub struct Scorer<'a> {
    pub git: &'a dyn Git,
    pub repository: &'a Path,
    pub limits: DetectorConfig,
}

impl Scorer<'_> {
    /// `known` becomes what is measured at this commit.
    pub async fn score(&self, moment: Moment, known: &mut Known) -> Result<PastScore, String> {
        let files = self.git.files_at(self.repository, &moment.commit).await?;
        let files = files.into_iter().filter(is_code);
        let (same, new): (Vec<_>, Vec<_>) = files
            .map(|file| (file.content, file.path))
            .partition(|file| known.contains_key(file));
        let same = same
            .into_iter()
            .filter_map(|file| known.remove_entry(&file));
        let mut now: Known = same.collect();
        for some in new.chunks(AT_ONCE) {
            now.extend(self.measure(some).await?);
        }
        let mut measured: Vec<_> = now.values().cloned().collect();
        *known = now;
        let limits = self.limits.clone();
        blocking(move || {
            measured.sort_unstable_by(|one, other| one.path.cmp(&other.path));
            let files = measured
                .iter()
                .filter_map(|file| Some((&*file.path, file.metrics.as_deref()?, file.is_test)));
            Ok(PastScore {
                scores: together(files, &limits),
                commit: moment.commit,
                time: moment.time,
                day: moment.day,
            })
        })
        .await
    }

    async fn measure(&self, files: &[(String, String)]) -> Result<Known, String> {
        let names: Vec<_> = files.iter().map(|(content, _)| &**content).collect();
        let texts = self.git.contents(self.repository, &names).await?;
        let files: Vec<_> = files.iter().cloned().zip(texts).collect();
        let stop = CancellationToken::new();
        let _stops = stop.clone().drop_guard();
        blocking(move || {
            let measured = in_parallel(&files, &stop, |((content, path), text)| {
                let place = RootRelativePath::new(path).ok()?;
                let measured = Measured::new(place, text);
                Some(((content.clone(), path.clone()), Arc::new(measured)))
            });
            Ok(measured.into_iter().flatten().collect())
        })
        .await
    }
}

fn is_code(file: &OldFile) -> bool {
    language_of(&file.path).is_some()
        && file.size <= LONGEST
        && ignored_directory(Path::new(&file.path)).is_none()
}

/// The scores of all these files. Only their code counts, and what they have in common.
pub fn together<'a>(
    files: impl Iterator<Item = (&'a str, &'a FileMetrics, bool)>,
    limits: &DetectorConfig,
) -> Scores {
    let files: Vec<_> = files.collect();
    let copies = DuplicateIndex::build(files.iter().copied(), &limits.duplicated_code);
    let points = ScoringConfig::default();
    let health = |&(path, metrics, is_test): &(&str, &FileMetrics, bool)| {
        let context = FileContext::new(path, metrics)
            .with_test(is_test)
            .with_duplicates(copies.duplicates_in(path));
        FileHealth {
            path: path.into(),
            nloc: metrics.nloc,
            test: is_test,
            hotspot: false,
            score: Some(score_file(&detect_file(&context, limits), &points)),
            fix_commits: None,
        }
    };
    let all: Vec<_> = files.iter().map(health).collect();
    Scores {
        all: repository_health(&all, &RollupConfig::default()).maintainability_average,
        files: file_scores(&all),
    }
}
