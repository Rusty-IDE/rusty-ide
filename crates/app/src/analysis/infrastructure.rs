//! Files that say how a project is built and where it runs: Terraform, pipelines, Docker, Kubernetes and others.
//!
//! Nobody imports them, so they are looked for in all folders. The core has the rules. Some of them compare files, such as a variable
//! that no other file uses, so all are read every time.

use std::{fs, path::Path};

use ignore::{DirEntry, WalkBuilder};
use rusty_code_health::{score_file, Finding, ScoringConfig};
use rusty_git_analysis::{FileSignals, SignalSummary};
use rusty_infra_analysis::{
    analyse, history_findings, is_candidate, scoring_config, InfraConfig, InfraContext, InfraGraph,
    InfraKind,
};
use rusty_repo_model::repository_intelligence::{content_hash, ignored_directory};
use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;

use super::AnalysedFile;

/// Longer files are not written by people.
const LONGEST: u64 = 1024 * 1024;

/// What Terraform and Terragrunt download, and what Rusty writes.
const NOT_OF_THE_PROJECT: [&str; 3] = [".terraform", ".terragrunt-cache", ".rusty"];

/// What is special about such a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunsOn {
    pub kind: InfraKind,
    /// Without empty ones and comments.
    pub lines: u32,
}

/// What the rules have to know about the other files.
pub struct Infrastructure {
    /// All files of the repository, because some rules are about files that are missing.
    all: Vec<String>,
    pub connections: InfraGraph,
    points: ScoringConfig,
}

/// The path of a file, and what is in it.
pub type Text = (String, String);

/// How a file was changed, and how all of them were.
pub type Changes<'a> = (&'a FileSignals, &'a SignalSummary);

/// Whether this can be such a file, by its name.
pub fn is_infrastructure(path: &Path) -> bool {
    path.to_str().is_some_and(is_candidate)
}

/// Reads all of them that are in this repository, and what they have to do with each other.
pub fn read(repository: &Path, stop: &CancellationToken) -> (Infrastructure, Vec<Text>) {
    let mut all = Vec::new();
    let mut texts = Vec::new();
    let is_wanted = |entry: &DirEntry| entry.depth() == 0 || !is_left_out(entry);
    let folders = WalkBuilder::new(repository)
        // Pipelines are in folders such as `.github`.
        .hidden(false)
        .filter_entry(is_wanted)
        .build();
    for entry in folders.flatten().take_while(|_| !stop.is_cancelled()) {
        let path = entry.path().strip_prefix(repository).ok();
        let is_file = entry.file_type().is_some_and(|kind| kind.is_file());
        let Some(path) = path.and_then(Path::to_str).filter(|_| is_file) else {
            continue;
        };
        let is_short = || entry.metadata().is_ok_and(|about| about.len() <= LONGEST);
        if is_candidate(path) && is_short() {
            let text = fs::read_to_string(entry.path()).ok();
            texts.extend(text.map(|text| (path.to_owned(), text)));
        }
        all.push(path.to_owned());
    }
    let pairs: Vec<_> = texts
        .iter()
        .map(|(path, text)| (&**path, &**text))
        .collect();
    let infrastructure = Infrastructure {
        connections: InfraGraph::build(&pairs, &all),
        all,
        points: scoring_config(),
    };
    (infrastructure, texts)
}

/// Repositories inside of this one are analysed for themselves.
fn is_left_out(folder: &DirEntry) -> bool {
    let name = folder.file_name();
    ignored_directory(Path::new(name)).is_some()
        || NOT_OF_THE_PROJECT.iter().any(|one| name == *one)
        || folder.path().join(".git").exists()
}

impl Infrastructure {
    /// `None` when it is no such file. That can depend on what is in it.
    pub fn look_at(
        &self,
        path: &str,
        text: &str,
        changes: Option<Changes<'_>>,
    ) -> Option<AnalysedFile> {
        if !is_candidate(path) {
            return None;
        }
        let around = InfraContext {
            repo_files: Some(&self.all),
            graph: Some(&self.connections),
        };
        let (kind, mut findings) = analyse(path, text, &around, &InfraConfig::default())?;
        let lines = count_lines(text);
        if kind != InfraKind::RepoConfig {
            findings.extend(of_history(path, lines, changes));
        } else if findings.is_empty() {
            // Nobody wants to read that a `.gitignore` is good.
            return None;
        }
        Some(AnalysedFile {
            path: path.into(),
            content: content_hash(text.as_bytes()),
            is_test: false,
            users: 0,
            metrics: None,
            runs_on: Some(RunsOn { kind, lines }),
            changes: changes.map(|(changes, _)| changes.clone()),
            score: Some(score_file(&findings, &self.points)),
            findings,
        })
    }
}

fn of_history(path: &str, lines: u32, changes: Option<Changes<'_>>) -> Vec<Finding> {
    changes.map_or_else(Vec::new, |(changes, all)| {
        history_findings(path, lines, changes, all)
    })
}

fn count_lines(text: &str) -> u32 {
    let lines = text.lines().map(str::trim);
    let is_code =
        |line: &&str| !line.is_empty() && !line.starts_with('#') && !line.starts_with("//");
    u32::try_from(lines.filter(is_code).count()).unwrap_or(u32::MAX)
}
