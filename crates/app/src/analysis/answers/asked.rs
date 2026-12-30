//! Finds the repository of each path that the agent asks about.

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

use rusty_core::protocol::WorkspacePath;

use crate::git::{Kind, Repository};

use super::text::list;

/// So many repositories are named.
const MOST: usize = 30;

/// See the module.
#[derive(Default)]
pub struct Asked {
    /// The paths by their repository, as seen from it. An empty one is all of it.
    pub known: BTreeMap<PathBuf, Vec<String>>,
    /// These are in no repository.
    unknown: Vec<String>,
}

/// Without paths, it is about the whole project. A folder with repositories in it means all of them.
pub fn by_repository(project: &Path, all: &[Repository], paths: &[WorkspacePath]) -> Asked {
    let everything = [WorkspacePath::default()];
    let paths = if paths.is_empty() { &everything } else { paths };
    let mut asked = Asked::default();
    for path in paths {
        // This takes the point away that means the project.
        let full: PathBuf = project.join(path.as_str()).components().collect();
        let around = all.iter().filter(|one| full.starts_with(&one.folder));
        let nearest = around.max_by_key(|one| one.folder.as_os_str().len());
        let is_inside = |one: &&Repository| {
            one.kind != Kind::Worktree && one.folder.starts_with(&full) && one.folder != full
        };
        let inside: Vec<_> = all.iter().filter(is_inside).collect();
        if nearest.is_none() && inside.is_empty() {
            asked.unknown.push(path.as_str().into());
        }
        for one in nearest.into_iter().chain(inside) {
            let rest = full.strip_prefix(&one.folder);
            let rest = rest.map(|rest| rest.to_string_lossy().replace('\\', "/"));
            let paths = asked.known.entry(one.folder.clone()).or_default();
            paths.push(rest.unwrap_or_default());
        }
    }
    asked
}

impl Asked {
    /// The repository of the only path, and where it is in there.
    pub fn of_file(mut self) -> Option<(PathBuf, String)> {
        let (repository, mut paths) = self.known.pop_first()?;
        Some((repository, paths.pop()?))
    }

    /// What there is to say before the answers.
    pub fn remarks(&self, project: &Path) -> Vec<String> {
        let unknown = self.unknown.iter().map(|path| match path.as_str() {
            "." => {
                "There is no Git repository in this project. Only repositories are analysed.".into()
            }
            path => format!("{path} is in no Git repository. Only repositories are analysed."),
        });
        let mut remarks: Vec<_> = unknown.collect();
        if self.known.len() > 1 {
            let names = self.known.keys().map(|one| {
                let name = one.strip_prefix(project).unwrap_or(one).display();
                Some(name.to_string()).filter(|name| !name.is_empty())
            });
            let names = names.map(|name| name.unwrap_or_else(|| ".".into()));
            remarks.push(format!(
                "These are {} repositories, each with a history of its own: {}.",
                self.known.len(),
                list(names, MOST)
            ));
        }
        remarks
    }
}
