//! Finds what is wrong with each file, and gives it a score.

use std::{collections::HashMap, path::Path};

use rusty_code_health::{
    detect_file, duplication::DuplicateIndex, score_file, DetectorConfig, FileContext,
    ScoringConfig,
};
use rusty_git_analysis::{FileSignals, GitIndex};
use rusty_repo_model::repository_intelligence::RepositorySnapshot;

use super::{connections::Connections, measure::Measured, AnalysedFile};

/// Looks at all files together, because copies, tests and users of a file are in other files.
pub fn judge(
    files: Vec<Measured>,
    snapshot: &RepositorySnapshot,
    history: Option<&GitIndex>,
) -> Vec<AnalysedFile> {
    let connections = Connections::new(snapshot, &files);
    let judge = Judge {
        many_users: connections.many_users(&files),
        copies: DuplicateIndex::build(
            files
                .iter()
                .filter_map(|file| Some((&*file.path, file.metrics.as_deref()?, file.is_test))),
            &DetectorConfig::default().duplicated_code,
        ),
        connections,
        changes: history
            .iter()
            .flat_map(|history| &history.signals)
            .map(|one| (one.file.as_path(), one))
            .collect(),
        history,
        limits: DetectorConfig::default(),
        points: ScoringConfig::default(),
    };
    files.into_iter().map(|file| judge.look_at(file)).collect()
}

struct Judge<'a> {
    connections: Connections<'a>,
    many_users: Option<u32>,
    copies: DuplicateIndex,
    /// How each file was changed.
    changes: HashMap<&'a Path, &'a FileSignals>,
    history: Option<&'a GitIndex>,
    limits: DetectorConfig,
    points: ScoringConfig,
}

impl Judge<'_> {
    fn look_at(&self, file: Measured) -> AnalysedFile {
        let changes = self.changes.get(file.place.as_path()).copied();
        let users = self.connections.users(&file);
        let tests = self.connections.tests_of(&file);
        let findings = file.metrics.as_ref().map(|metrics| {
            let mut known = FileContext::new(&file.path, metrics)
                .with_importers(users, self.many_users)
                .with_test(file.is_test)
                .with_duplicates(self.copies.duplicates_in(&file.path))
                .with_tests(&tests);
            if let (Some(changes), Some(history)) = (changes, self.history) {
                known = known.with_history(changes, &history.signal_summary);
            }
            detect_file(&known, &self.limits)
        });
        AnalysedFile {
            score: findings.as_ref().map(|all| score_file(all, &self.points)),
            findings: findings.unwrap_or_default(),
            changes: changes.cloned(),
            users,
            path: file.path,
            content: file.content,
            is_test: file.is_test,
            metrics: file.metrics,
        }
    }
}
