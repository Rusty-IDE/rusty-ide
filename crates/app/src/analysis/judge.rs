//! Finds what is wrong with each file, and gives it a score.

use std::{collections::HashMap, path::Path};

use rusty_code_health::{
    detect_file, duplication::DuplicateIndex, score_file, DetectorConfig, FileContext,
    ScoringConfig,
};
use rusty_git_analysis::{FileSignals, GitIndex};
use rusty_repo_model::repository_intelligence::{RepositorySnapshot, RootRelativePath};

use super::{
    connections::Connections, infrastructure::Infrastructure, measure::Measured, AnalysedFile,
};

/// Knows all files, because copies, tests and users of a file are in other files.
pub struct Judge<'a> {
    connections: Connections<'a>,
    many_users: Option<u32>,
    copies: DuplicateIndex,
    /// How each file was changed.
    changes: HashMap<&'a Path, &'a FileSignals>,
    history: Option<&'a GitIndex>,
    limits: DetectorConfig,
    points: ScoringConfig,
    infrastructure: &'a Infrastructure,
}

impl<'a> Judge<'a> {
    pub fn new(
        files: &[Measured],
        snapshot: &'a RepositorySnapshot,
        history: Option<&'a GitIndex>,
        limits: DetectorConfig,
        infrastructure: &'a Infrastructure,
    ) -> Self {
        let connections = Connections::new(snapshot, files);
        let measured = files
            .iter()
            .filter_map(|file| Some((&*file.path, file.metrics.as_deref()?, file.is_test)));
        let changes = history.iter().flat_map(|history| &history.signals);
        Self {
            many_users: connections.many_users(files),
            copies: DuplicateIndex::build(measured, &limits.duplicated_code),
            connections,
            changes: changes.map(|one| (one.file.as_path(), one)).collect(),
            history,
            limits,
            points: ScoringConfig::default(),
            infrastructure,
        }
    }

    /// This text of a file, whatever it is about.
    pub fn look_at_text(&self, path: &str, text: &[u8]) -> Option<AnalysedFile> {
        let infrastructure = str::from_utf8(text).ok();
        let infrastructure =
            infrastructure.and_then(|text| self.look_at_infrastructure(path, text));
        infrastructure.or_else(|| {
            let place = RootRelativePath::new(path).ok()?;
            Some(self.look_at(Measured::new(place, text)))
        })
    }

    /// `None` when it is something else.
    pub fn look_at_infrastructure(&self, path: &str, text: &str) -> Option<AnalysedFile> {
        let changes = self.changes.get(Path::new(path)).copied();
        let changes = changes.zip(self.history.map(|history| &history.signal_summary));
        self.infrastructure.look_at(path, text, changes)
    }

    pub fn look_at(&self, file: Measured) -> AnalysedFile {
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
            runs_on: None,
        }
    }
}
