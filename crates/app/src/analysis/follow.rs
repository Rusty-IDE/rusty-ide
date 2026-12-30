//! Notices when a repository has to be analysed: when it is found, and when its code or its commits change.

use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use async_trait::async_trait;
use tokio::{
    sync::broadcast,
    time::{timeout, Instant},
};

use crate::{
    files::Changed,
    git::{Kind, Repository},
    processes::{Process, Processes, SignsOfLife},
    projects::{watch_files::next_change, Project},
};

use super::{languages, AnalyseCode};

/// An agent and people change several files in a row. An analysis begins when nothing changed for so long.
const QUIET: Duration = Duration::from_secs(3);

/// It begins at the latest after so long.
const LONGEST: Duration = Duration::from_secs(30);

/// The process. It starts the one that analyses.
pub struct FollowCode {
    pub project: Arc<Project>,
    pub processes: Processes,
    pub analyse: Arc<AnalyseCode>,
}

#[async_trait]
impl Process for FollowCode {
    fn name(&self) -> &'static str {
        "Changes in the code"
    }

    /// It only waits for something to happen.
    fn patience(&self) -> Option<Duration> {
        None
    }

    async fn run(&self, _: SignsOfLife) -> Result<(), String> {
        let (mut disk, mut list) = (self.project.disk(), self.project.repositories().changes());
        let mut known = BTreeSet::new();
        loop {
            let all = self.wanted(&list.borrow_and_update());
            let folders: BTreeSet<_> = all.iter().map(|one| one.folder.clone()).collect();
            self.project.analyses().only(&folders);
            self.ask_for(folders.difference(&known).cloned());
            known = folders;
            let changed = tokio::select! {
                changed = next_change(&mut disk) => changed?,
                news = list.changed() => match news {
                    Ok(()) => continue,
                    Err(_) => return Ok(()),
                },
            };
            let changed = until_quiet(&mut disk, changed).await?;
            self.ask_for(affected(&all, &changed));
        }
    }
}

impl FollowCode {
    /// All but the worktrees, because their code is nearly the same. One that was opened as the project counts.
    fn wanted(&self, all: &[Repository]) -> Vec<Repository> {
        let is_opened = |one: &Repository| self.project.folder().starts_with(&one.folder);
        let is_wanted = |one: &&Repository| one.kind != Kind::Worktree || is_opened(one);
        all.iter().filter(is_wanted).cloned().collect()
    }

    fn ask_for(&self, repositories: impl IntoIterator<Item = PathBuf>) {
        if self.project.analyses().ask_for(repositories) {
            self.processes.start(self.analyse.clone());
        }
    }
}

async fn until_quiet(
    disk: &mut broadcast::Receiver<Changed>,
    mut changed: Changed,
) -> Result<Changed, String> {
    let end = Instant::now() + LONGEST;
    while Instant::now() < end {
        match timeout(QUIET, next_change(disk)).await {
            Ok(more) => changed.add(more?),
            Err(_) => break,
        }
    }
    Ok(changed)
}

/// The repositories whose analysis can be different after this.
fn affected(all: &[Repository], changed: &Changed) -> Vec<PathBuf> {
    let Changed::These(paths) = changed else {
        return all.iter().map(|one| one.folder.clone()).collect();
    };
    // The rules of the project can be for all of them.
    if paths.iter().any(|path| languages::are_rules(path)) {
        return all.iter().map(|one| one.folder.clone()).collect();
    }
    let is_affected = |one: &&Repository| {
        let changes = |path: &PathBuf| {
            one.is_history(path) || (is_nearest(one, all, path) && is_code_of(one, path))
        };
        paths.iter().any(changes)
    };
    let affected = all.iter().filter(is_affected);
    affected.map(|one| one.folder.clone()).collect()
}

/// A repository can be in a folder of another one.
fn is_nearest(one: &Repository, all: &[Repository], path: &Path) -> bool {
    let around = all.iter().filter(|other| path.starts_with(&other.folder));
    let nearest = around.max_by_key(|other| other.folder.as_os_str().len());
    nearest.is_some_and(|nearest| nearest.folder == one.folder)
}

fn is_code_of(one: &Repository, path: &Path) -> bool {
    path.strip_prefix(&one.folder).is_ok_and(languages::matters)
}
