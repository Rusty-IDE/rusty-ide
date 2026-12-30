//! What is known about one repository, with paths as the agent writes them.

use std::path::{Path, PathBuf};

use rusty_git_analysis::{CoChange, GitIndex};
use rusty_repo_model::framework_relations::{FrameworkRelation, RelationKind};

use crate::analysis::{analyser::Known, AnalysedFile, Issue};

use super::{
    graph::{text, Graph},
    text::{list, together},
};

/// So many routes of one file are named.
const MOST_ROUTES: usize = 4;

/// See the module.
pub struct View<'a> {
    pub known: &'a Known,
    pub graph: Graph<'a>,
    repository: &'a Path,
    project: &'a Path,
}

impl<'a> View<'a> {
    pub fn new(known: &'a Known, repository: &'a Path, project: &'a Path) -> Self {
        Self {
            graph: Graph::new(&known.snapshot, &known.infrastructure.connections),
            known,
            repository,
            project,
        }
    }

    /// Where a file of the repository is on the disk.
    pub fn full(&self, path: &str) -> PathBuf {
        self.repository.join(path)
    }

    /// A path of the repository, as the agent has to write it.
    pub fn shown(&self, path: &str) -> String {
        self.place(&self.full(path))
    }

    /// The same for a full path.
    pub fn place(&self, full: &Path) -> String {
        let shown = match full.strip_prefix(self.project) {
            Ok(inside) => inside.to_string_lossy().replace('\\', "/"),
            // Only a part of the repository is open.
            Err(_) => {
                let opened = self.project.strip_prefix(self.repository);
                let levels = opened.map_or(0, |opened| opened.components().count());
                let path = full.strip_prefix(self.repository).unwrap_or(full);
                "../".repeat(levels) + &path.to_string_lossy().replace('\\', "/")
            }
        };
        match shown.trim_end_matches('/') {
            "" => ".".into(),
            shown => shown.into(),
        }
    }

    /// Whether the project has others, too.
    pub fn is_one_of_several(&self) -> bool {
        self.repository != self.project && self.repository.starts_with(self.project)
    }

    /// Paths in one line.
    pub fn list<'b>(&self, paths: impl IntoIterator<Item = &'b str>, most: usize) -> String {
        let mut paths = paths.into_iter().map(|path| self.shown(path));
        let shown: Vec<_> = paths.by_ref().take(most).collect();
        let shown = together(&shown);
        match paths.count() {
            0 => shown,
            more => format!("{shown} and {more} more"),
        }
    }

    pub fn file(&self, path: &str) -> Option<&'a AnalysedFile> {
        self.known.analysis.file(path)
    }

    /// The file with this path, or all files of this folder.
    pub fn files(&self, path: &str) -> Vec<&'a AnalysedFile> {
        let is_meant = |file: &&AnalysedFile| {
            let rest = file.path.strip_prefix(path);
            path.is_empty() || rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
        };
        let all = self.known.analysis.files.iter();
        all.filter(is_meant).collect()
    }

    /// What to say about a path without code.
    pub fn no_code(&self, path: &str) -> String {
        let full = self.repository.join(path);
        let why = if full.is_dir() {
            "holds no code that can be analysed. List its files instead"
        } else if full.exists() {
            "is no code that can be analysed. Read it instead"
        } else {
            "does not exist"
        };
        format!("{} {why}.", self.shown(path))
    }

    /// Why something is an issue. It can name other files.
    pub fn reason(&self, issue: &Issue<'_>) -> String {
        let (reason, top) = (issue.reason(), self.shown(""));
        if issue.is_copy() && top != "." {
            format!("{reason} These paths start at {top}/.")
        } else {
            reason.into()
        }
    }

    pub fn history(&self) -> Option<&'a GitIndex> {
        Some(&self.known.history.as_ref()?.index)
    }

    /// Files that were often changed in the same commits as this one. The closest is first.
    pub fn partners(&self, path: &'a str) -> impl Iterator<Item = &'a CoChange> {
        let pairs = self.history().map(|history| &history.co_changes);
        let pairs = pairs.into_iter().flatten();
        pairs.filter(move |pair| text(&pair.file) == path)
    }

    /// What a framework knows about a file, such as its routes.
    pub fn relations(&self, path: &'a str) -> impl Iterator<Item = &'a FrameworkRelation> {
        let all = self.known.snapshot.frameworks.relations.iter();
        all.filter(move |one| {
            text(&one.from) == path || one.to.as_ref().is_some_and(|to| text(to) == path)
        })
    }

    /// The routes and commands that these files offer, a few of each file.
    pub fn offers(&self, paths: impl IntoIterator<Item = &'a str>) -> Vec<String> {
        use RelationKind::{CommandExposedAs, RouteRegisteredTo};
        let of_file = |path: &'a str| {
            let offered = self.relations(path).filter(|one| {
                let is_offer = matches!(one.kind, RouteRegisteredTo | CommandExposedAs);
                is_offer && text(&one.from) == path
            });
            let labels = list(offered.map(|one| one.label.clone()), MOST_ROUTES);
            (!labels.is_empty()).then(|| format!("{labels} (in {})", self.shown(path)))
        };
        paths.into_iter().filter_map(of_file).collect()
    }
}
