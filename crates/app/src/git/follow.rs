//! Keeps every repository up to date, whoever changes something: the user, the agent, or Git in a terminal.
//!
//! # Why it is built this way
//! - Each repository has a task of its own. So a large one, for which Git needs long, holds up no other.
//! - A task rests after it looked, longer the longer that took. So a program that changes files all the time does not keep the
//!   computer busy with Git.
//! - What is outside the project is watched by itself: a worktree next to it, or a repository around it.

use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};

use async_trait::async_trait;
use tokio::{
    sync::{
        broadcast::{self, error::RecvError},
        Notify, Semaphore,
    },
    time::sleep,
};
use tokio_util::task::AbortOnDropHandle;

use crate::{
    files::{Changed, Heard, Watcher},
    processes::{Process, SignsOfLife},
    projects::Project,
    state::SharedState,
    threads::blocking,
};

use super::{
    search::{self, may_hold_one},
    Git, Repositories, Repository,
};

/// How many repositories are looked at in the same moment.
const AT_ONCE: usize = 4;

/// The process.
pub struct FollowRepositories {
    pub project: Arc<Project>,
    pub state: SharedState,
    pub watcher: Arc<dyn Watcher>,
}

#[async_trait]
impl Process for FollowRepositories {
    fn name(&self) -> &'static str {
        "Changes in Git"
    }

    /// It only waits for something to happen.
    fn patience(&self) -> Option<Duration> {
        None
    }

    async fn run(&self, _: SignsOfLife) -> Result<(), String> {
        let all = self.project.repositories();
        let (mut disk, mut list) = (self.project.disk(), all.changes());
        let outside = Heard::default();
        let mut followed = Followed::new(self, outside.clone());
        loop {
            followed.only(&all.now());
            let changed = tokio::select! {
                changed = next(&mut disk) => changed?,
                changed = outside.next() => changed,
                news = list.changed() => match news {
                    Ok(()) => continue,
                    Err(_) => return Ok(()),
                },
            };
            followed.look_again(&changed);
            self.search_again(&changed).await?;
        }
    }
}

impl FollowRepositories {
    /// Repositories can come and go.
    async fn search_again(&self, changed: &Changed) -> Result<(), String> {
        let (all, project) = (self.project.repositories(), self.project.folder());
        let (inside, folders) = match changed {
            Changed::Anything => (BTreeSet::new(), BTreeSet::from([project.to_owned()])),
            Changed::These(paths) => {
                let git = paths.iter().filter_map(|path| repository_of(path));
                (git.collect(), new_folders(paths.clone(), project).await?)
            }
        };
        for folder in folders {
            // It may be gone again.
            search::inside(&folder, |found| all.add(&found)).await.ok();
        }
        let list = all.clone();
        blocking(move || {
            inside.iter().for_each(|folder| list.add(folder));
            list.look_over();
            Ok(())
        })
        .await?;
        all.select(&self.state);
        Ok(())
    }
}

/// What changed next in the project. When some of it was missed, it may be anything.
async fn next(disk: &mut broadcast::Receiver<Changed>) -> Result<Changed, String> {
    match disk.recv().await {
        Ok(changed) => Ok(changed),
        Err(RecvError::Lagged(_)) => Ok(Changed::Anything),
        Err(RecvError::Closed) => Err("The project is closed.".into()),
    }
}

/// The folder whose `.git` this is, or is in.
fn repository_of(path: &Path) -> Option<PathBuf> {
    let git = path.ancestors().find(|path| path.ends_with(".git"))?;
    git.parent().map(Into::into)
}

/// Those of the paths that are folders in which a repository may be. One that was moved here brings all that is in it.
async fn new_folders(
    paths: BTreeSet<PathBuf>,
    project: &Path,
) -> Result<BTreeSet<PathBuf>, String> {
    let project = project.to_owned();
    let may_hold = move |path: &PathBuf| {
        let inside = path.strip_prefix(&project);
        inside.is_ok_and(|path| path.iter().all(may_hold_one)) && path.is_dir()
    };
    blocking(move || Ok(paths.into_iter().filter(may_hold).collect())).await
}

/// The repositories that are followed now.
struct Followed<'a> {
    process: &'a FollowRepositories,
    turns: Arc<Semaphore>,
    /// What changes in the folders outside the project.
    outside: Heard,
    all: BTreeMap<PathBuf, One>,
}

struct One {
    repository: Repository,
    look: Arc<Notify>,
    _looks: AbortOnDropHandle<()>,
    /// Of its folders that are outside the project.
    _watches: Vec<Box<dyn Send>>,
}

impl<'a> Followed<'a> {
    fn new(process: &'a FollowRepositories, outside: Heard) -> Self {
        Self {
            process,
            turns: Arc::new(Semaphore::new(AT_ONCE)),
            outside,
            all: BTreeMap::new(),
        }
    }

    /// Follows these and no others.
    fn only(&mut self, these: &[Repository]) {
        let is_wanted = |one: &One| these.iter().any(|this| this.is_same(&one.repository));
        self.all.retain(|_, one| is_wanted(one));
        for new in these {
            if !self.all.contains_key(&new.folder) {
                self.all.insert(new.folder.clone(), self.follow(new));
            }
        }
    }

    fn follow(&self, repository: &Repository) -> One {
        let look = Arc::new(Notify::new());
        let looks = keep_looking(Looks {
            folder: repository.folder.clone(),
            git: self.process.project.git().clone(),
            all: self.process.project.repositories().clone(),
            turns: self.turns.clone(),
            again: look.clone(),
        });
        One {
            repository: repository.clone(),
            look,
            _looks: AbortOnDropHandle::new(tokio::spawn(looks)),
            _watches: self.watch(repository),
        }
    }

    fn watch(&self, repository: &Repository) -> Vec<Box<dyn Send>> {
        let project = self.process.project.folder();
        let Repository {
            folder,
            git_folder,
            shared_folder,
            ..
        } = repository;
        let is_outside = |path: &&PathBuf| !path.starts_with(project);
        let folders = BTreeSet::from([folder, git_folder, shared_folder]);
        let watches = folders.into_iter().filter(is_outside).filter_map(|path| {
            // Without it, this one is looked at only when something in the project changes.
            let tell = self.outside.tell();
            self.process.watcher.watch(path, tell).ok()
        });
        watches.collect()
    }

    /// Looks again at those for which this can make a difference.
    fn look_again(&self, changed: &Changed) {
        for one in self.all.values() {
            let Repository {
                folder,
                git_folder,
                shared_folder,
                ..
            } = &one.repository;
            let places = [folder, git_folder, shared_folder];
            if places.iter().any(|place| changed.is_below(place)) {
                one.look.notify_one();
            }
        }
    }
}

/// What the task of a repository needs.
struct Looks {
    folder: PathBuf,
    git: Arc<dyn Git>,
    all: Repositories,
    turns: Arc<Semaphore>,
    /// Remembers what happens while the task looks or rests.
    again: Arc<Notify>,
}

async fn keep_looking(looks: Looks) {
    loop {
        // It is never closed.
        let turn = looks.turns.acquire().await;
        let began = Instant::now();
        let standing = looks.git.look(&looks.folder).await;
        let took = began.elapsed();
        drop(turn);
        looks.all.tell(&looks.folder, standing);
        sleep((took * 4).max(Duration::from_millis(200))).await;
        looks.again.notified().await;
    }
}
