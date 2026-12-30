//! What the analysis of a repository means for the user: how good all of it is, where it is worst, and what to do about it.
//!
//! [`Health`] is about the whole repository. `file.rs` adds what is to say about one file, `advice.rs` knows how each kind of issue
//! is solved, and `request.rs` writes the message with which the agent does that. `map.rs` lays the files out as a map.

mod advice;
mod file;
mod map;
mod of_infrastructure;
mod request;
mod squares;
#[cfg(test)]
mod tests;

use std::{cmp::Reverse, collections::BTreeMap, sync::Arc};

use rusty_code_health::{
    folder_rollups, registry, repository_health, RepositoryHealth, RollupConfig,
};
pub use rusty_code_health::{Band, FolderHealth, Severity};

pub use self::{
    file::{name_of_kind, Issue},
    map::{map, Tile, What},
    request::{ask_to_fix, skill_to_fix},
    squares::Place,
};

use super::{AnalysedFile, Analysis};

/// The list of folders begins on the level that has so many of them. One line that says `src` helps nobody.
const ENOUGH_FOLDERS: usize = 4;

/// It goes no deeper than this.
const DEEPEST: usize = 4;

/// See the module.
pub struct Health {
    analysis: Arc<Analysis>,
    /// The files by their place in the analysis, the worst one first.
    worst_first: Vec<usize>,
    /// The numbers of all files together.
    pub numbers: RepositoryHealth,
    /// The kinds of issues that were found, the most frequent one first.
    pub kinds: Vec<Kind>,
    /// The worst one first. `.` is the folder of the repository.
    pub folders: Vec<FolderHealth>,
    /// How many levels they go down. What is deeper counts for the one above it.
    depth: usize,
}

/// All issues of one kind.
pub struct Kind {
    /// How the core calls it.
    pub id: &'static str,
    /// What it means, in a sentence.
    pub about: &'static str,
    pub issues: usize,
    pub files: usize,
    pub worst: Severity,
}

/// Which files the user wants to see. Each part that is set takes some away.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Filter {
    /// Is in the path.
    pub text: String,
    /// Is in this line of [`Health::folders`].
    pub folder: Option<String>,
    pub band: Option<Band>,
    /// Has an issue of this [`Kind`].
    pub kind: Option<&'static str>,
    pub without_tests: bool,
    /// Only files such as Terraform and pipelines.
    pub only_infrastructure: bool,
}

impl Health {
    pub fn of(analysis: Arc<Analysis>) -> Self {
        let files = &analysis.files;
        let all: Vec<_> = files.iter().map(AnalysedFile::for_numbers).collect();
        let mut worst_first: Vec<_> = (0..files.len()).collect();
        worst_first.sort_by(|&one, &other| files[one].compare(&files[other]));
        let is_enough = |depth: &usize| folder_rollups(&all, *depth).len() >= ENOUGH_FOLDERS;
        let depth = (1..DEEPEST).find(is_enough).unwrap_or(DEEPEST);
        Self {
            worst_first,
            numbers: repository_health(&all, &RollupConfig::default()),
            kinds: kinds(files),
            folders: folder_rollups(&all, depth),
            depth,
            analysis,
        }
    }

    /// What it was made from.
    pub fn analysis(&self) -> &Arc<Analysis> {
        &self.analysis
    }

    /// Whether there are files such as Terraform and pipelines.
    pub fn has_infrastructure(&self) -> bool {
        let mut files = self.analysis.files.iter();
        files.any(|file| file.runs_on.is_some())
    }

    /// The files that fit, the worst one first.
    pub fn files(&self, filter: &Filter) -> Vec<&AnalysedFile> {
        let text = filter.text.trim().to_lowercase();
        let files = self
            .worst_first
            .iter()
            .map(|&place| &self.analysis.files[place]);
        let files = files.filter(|file| filter.lets_through(file, &text));
        let is_in = |file: &&AnalysedFile| match &filter.folder {
            Some(folder) => folder_of(&file.path, self.depth) == *folder,
            None => true,
        };
        files.filter(is_in).collect()
    }
}

/// The line of the folders to which a file belongs.
fn folder_of(path: &str, depth: usize) -> String {
    let folder = path.rsplit_once('/').map_or(".", |(folder, _)| folder);
    let parts: Vec<_> = folder.split('/').take(depth).collect();
    parts.join("/")
}

impl Filter {
    /// `text` is the one of the filter, made ready for comparing.
    fn lets_through(&self, file: &AnalysedFile, text: &str) -> bool {
        let has = |kind: &str| file.findings.iter().any(|one| one.detector == kind);
        file.path.to_lowercase().contains(text)
            && self.band.is_none_or(|band| file.band() == Some(band))
            && self.kind.is_none_or(has)
            && !(self.without_tests && file.is_test)
            && !(self.only_infrastructure && file.runs_on.is_none())
    }
}

fn kinds(files: &[AnalysedFile]) -> Vec<Kind> {
    let mut found = BTreeMap::<&str, (usize, usize, Severity)>::new();
    for file in files {
        let mut in_file = BTreeMap::<&str, (usize, Severity)>::new();
        for one in &file.findings {
            let (issues, worst) = in_file.entry(&one.detector).or_insert((0, one.severity));
            *issues += 1;
            *worst = one.severity.max(*worst);
        }
        for (kind, (more, severity)) in in_file {
            let (issues, files, worst) = found.entry(kind).or_insert((0, 0, severity));
            *issues += more;
            *files += 1;
            *worst = severity.max(*worst);
        }
    }
    let of_code = registry()
        .into_iter()
        .map(|kind| (kind.id(), kind.summary()));
    let of_others = rusty_infra_analysis::registry().into_iter();
    let of_others = of_others.map(|kind| (kind.id(), kind.summary()));
    let kinds = of_code.chain(of_others).filter_map(|(id, about)| {
        let (issues, files, worst) = found.remove(id)?;
        Some(Kind {
            id,
            about,
            issues,
            files,
            worst,
        })
    });
    let mut kinds: Vec<_> = kinds.collect();
    kinds.sort_by_key(|kind| Reverse(kind.issues));
    kinds
}
