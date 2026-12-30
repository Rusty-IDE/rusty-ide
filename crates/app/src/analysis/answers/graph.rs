//! Which files use each other: by their imports, and modules and units of infrastructure by their sources.

use std::{
    collections::{BTreeSet, HashMap},
    path::Path,
};

use rusty_infra_analysis::InfraGraph;
use rusty_repo_model::{
    import_graph::{ImportEdge, Resolution},
    repository_intelligence::{RepositorySnapshot, RootRelativePath},
    test_files::is_test_file,
};

use crate::analysis::connections::topic;

/// So many letters of a name must be the same before a test belongs to a file because of it.
const SHORTEST_NAME: usize = 3;

/// See the module.
pub struct Graph<'a> {
    snapshot: &'a RepositorySnapshot,
    users: Links<'a>,
    used: Links<'a>,
}

type Links<'a> = HashMap<&'a str, BTreeSet<&'a str>>;

pub fn text(path: &RootRelativePath) -> &str {
    path.as_path().to_str().unwrap_or_default()
}

pub fn is_test(path: &str) -> bool {
    is_test_file(Path::new(path))
}

impl<'a> Graph<'a> {
    pub fn new(snapshot: &'a RepositorySnapshot, infrastructure: &'a InfraGraph) -> Self {
        let (mut users, mut used) = (Links::new(), Links::new());
        for edge in &snapshot.imports.edges {
            let user = text(&edge.fact.importing_file);
            let target = edge.resolution.target_file().map(text);
            if let Some(target) = target.filter(|target| *target != user) {
                users.entry(target).or_default().insert(user);
                used.entry(user).or_default().insert(target);
            }
        }
        for (user, target) in infrastructure.file_uses() {
            users.entry(target).or_default().insert(user);
            used.entry(user).or_default().insert(target);
        }
        Self {
            snapshot,
            users,
            used,
        }
    }

    /// The files that use this one.
    pub fn users(&self, path: &str) -> BTreeSet<&'a str> {
        self.users.get(path).cloned().unwrap_or_default()
    }

    /// The files that this one uses.
    pub fn used(&self, path: &str) -> BTreeSet<&'a str> {
        self.used.get(path).cloned().unwrap_or_default()
    }

    /// All imports of a file, also those of libraries.
    pub fn imports(&self, path: &str) -> impl Iterator<Item = &'a ImportEdge> + use<'a, '_> {
        let all = self.snapshot.imports.edges.iter();
        let path = path.to_owned();
        all.filter(move |edge| text(&edge.fact.importing_file) == path)
    }

    /// What a file imports that is no file of the repository.
    pub fn libraries(&self, path: &str) -> BTreeSet<String> {
        let names = self
            .imports(path)
            .filter_map(|edge| match &edge.resolution {
                Resolution::ResolvedInternal { .. } => None,
                Resolution::DeclaredExternal { package } => Some(package.clone()),
                _ => Some(edge.fact.spelling.clone()),
            });
        names.collect()
    }

    /// The files that import one of these, and those that import them in turn, so many times. These are not in it.
    pub fn reached(&self, paths: &BTreeSet<&str>, times: usize) -> BTreeSet<&'a str> {
        let mut last: BTreeSet<_> = paths.iter().flat_map(|path| self.users(path)).collect();
        let mut all = BTreeSet::new();
        for _ in 0..times {
            last.retain(|path| !paths.contains(path) && !all.contains(path));
            all.extend(last.iter().copied());
            last = last.iter().flat_map(|path| self.users(path)).collect();
        }
        all
    }

    /// The tests that import this file, directly or through another one, and those with its name.
    pub fn tests_of(&self, path: &str) -> BTreeSet<&'a str> {
        let mut tests = self.reached(&[path].into(), 2);
        let name = topic(path);
        let is_name = !["mod", "index", "lib", "main"].contains(&&*name);
        if is_name && name.len() >= SHORTEST_NAME {
            let all = self.snapshot.imports.files.iter();
            let all = all.map(|file| text(&file.path));
            tests.extend(all.filter(|test| topic(test) == name));
        }
        tests.retain(|test| is_test(test) && *test != path);
        tests
    }
}
