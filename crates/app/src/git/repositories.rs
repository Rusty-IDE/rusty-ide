//! The list of all repositories of a project.

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

use tokio::sync::watch;

use crate::state::SharedState;

use super::{Kind, Repository, Standing};

/// The list, sorted by folder. Everyone who follows it hears of every change. Cheap to share.
#[derive(Clone, Default)]
pub struct Repositories {
    list: watch::Sender<Vec<Repository>>,
    looks: watch::Sender<Looked>,
}

/// How often each repository was looked at, by its folder.
type Looked = BTreeMap<PathBuf, u64>;

/// The looks at one repository.
pub struct Looks {
    looks: watch::Receiver<Looked>,
    repository: PathBuf,
    seen: Option<u64>,
}

impl Looks {
    /// Waits for the next one, also when it was meanwhile. `None` when there will be no more.
    pub async fn next(&mut self) -> Option<()> {
        let now = |all: &Looked| all.get(&self.repository).copied();
        let seen = self.seen;
        let is_new = self.looks.wait_for(|all| now(all) != seen).await;
        let new = is_new.ok().and_then(|all| now(&all));
        self.seen = new;
        new.map(drop)
    }
}

impl Repositories {
    /// How it is now.
    pub fn now(&self) -> Vec<Repository> {
        self.list.borrow().clone()
    }

    /// Tells about every change.
    pub fn changes(&self) -> watch::Receiver<Vec<Repository>> {
        self.list.subscribe()
    }

    /// Tells about every look at this repository. Its files may be different then, even when the list is the same.
    pub fn looks_at(&self, repository: &Path) -> Looks {
        let looks = self.looks.subscribe();
        let seen = looks.borrow().get(repository).copied();
        Looks {
            looks,
            repository: repository.into(),
            seen,
        }
    }

    /// Adds the repository in this folder, when there is one that is not known yet.
    pub(super) fn add(&self, folder: &Path) {
        let Some(new) = Repository::at(folder) else {
            return;
        };
        self.list.send_if_modified(|all| {
            let Err(place) = all.binary_search_by(|one| one.folder.cmp(&new.folder)) else {
                return false;
            };
            all.insert(place, new);
            true
        });
    }

    /// Adds the worktrees of all of them, and forgets those that are gone.
    pub(super) fn look_over(&self) {
        let known = self.now();
        for worktree in known.iter().flat_map(Repository::worktrees) {
            self.add(&worktree);
        }
        let is_gone =
            |one: &Repository| !Repository::at(&one.folder).is_some_and(|now| now.is_same(one));
        let gone: Vec<_> = self.now().into_iter().filter(is_gone).collect();
        self.list.send_if_modified(|all| {
            all.retain(|one| !gone.iter().any(|gone| gone.is_same(one)));
            !gone.is_empty()
        });
        // Perhaps another one is in its place.
        for one in gone {
            self.add(&one.folder);
        }
    }

    /// Remembers how a repository is.
    pub(super) fn tell(&self, folder: &Path, standing: Result<Standing, String>) {
        self.list.send_if_modified(|all| {
            let mut all = all.iter_mut();
            let Some(one) = all.find(|one| one.folder == folder) else {
                return false;
            };
            let standing = Some(standing);
            let is_new = one.standing != standing;
            one.standing = standing;
            is_new
        });
        self.looks
            .send_modify(|looks| *looks.entry(folder.into()).or_default() += 1);
    }

    /// Selects one of them, unless one is selected.
    pub(super) fn select(&self, state: &SharedState) {
        let all = self.now();
        // A worktree is often outside the project, and rarely what the user begins with.
        let first = all.iter().find(|one| one.kind != Kind::Worktree);
        let first = first.or(all.first()).map(|one| one.folder.clone());
        state.change(|state| {
            let selected = state.repository.take();
            let selected = selected.filter(|folder| all.iter().any(|one| one.folder == *folder));
            state.repository = selected.or(first);
        });
    }
}

/// The repositories by the folder they are in, as seen from the project. Those of the project itself come first, with an empty
/// name, and those outside of it last.
pub fn grouped(all: &[Repository], project: &Path) -> Vec<(String, Vec<Repository>)> {
    let mut inside = BTreeMap::<String, Vec<Repository>>::new();
    let mut outside = Vec::new();
    for one in all {
        match one.folder.strip_prefix(project) {
            Ok(path) => {
                let group = path.parent().unwrap_or(path).display().to_string();
                inside.entry(group).or_default().push(one.clone());
            }
            Err(_) => outside.push(one.clone()),
        }
    }
    let outside = (!outside.is_empty()).then(|| ("Outside this folder".into(), outside));
    inside.into_iter().chain(outside).collect()
}
