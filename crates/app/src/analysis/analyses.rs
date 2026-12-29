//! What is known about the code of each repository of a project, and which of them wait to be analysed.

use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use tokio::sync::watch;

use super::Analysis;

/// See the module. Everyone who follows it hears of every new analysis. Cheap to share.
#[derive(Clone, Default)]
pub struct Analyses {
    done: watch::Sender<Done>,
    queue: Arc<Mutex<Queue>>,
}

/// The last analysis of each repository, by its folder.
pub type Done = BTreeMap<PathBuf, Arc<Analysis>>;

#[derive(Default)]
struct Queue {
    waiting: BTreeSet<PathBuf>,
    current: Option<PathBuf>,
    /// Whether a process works on it. It stays like this when the user stops that one, and when it hangs. So neither starts
    /// again by itself.
    has_worker: bool,
}

impl Analyses {
    /// How it is now.
    pub fn now(&self) -> Done {
        self.done.borrow().clone()
    }

    /// Tells about every change.
    pub fn changes(&self) -> watch::Receiver<Done> {
        self.done.subscribe()
    }

    /// The last analysis of this repository.
    pub fn of(&self, repository: &Path) -> Option<Arc<Analysis>> {
        self.done.borrow().get(repository).cloned()
    }

    pub(super) fn tell(&self, repository: &Path, analysis: Arc<Analysis>) {
        self.done.send_if_modified(|all| {
            let is_new = all.get(repository) != Some(&analysis);
            all.insert(repository.into(), analysis);
            is_new
        });
    }

    /// Lets these wait for an analysis. When it answers `true`, the caller has to start the process that does it.
    #[must_use]
    pub(super) fn ask_for(&self, repositories: impl IntoIterator<Item = PathBuf>) -> bool {
        let mut queue = self.queue();
        queue.waiting.extend(repositories);
        let is_needed = !queue.waiting.is_empty() && !queue.has_worker;
        queue.has_worker |= is_needed;
        is_needed
    }

    /// Forgets all but these.
    pub(super) fn only(&self, repositories: &BTreeSet<PathBuf>) {
        self.queue()
            .waiting
            .retain(|one| repositories.contains(one));
        self.done.send_if_modified(|all| {
            let before = all.len();
            all.retain(|one, _| repositories.contains(one));
            all.len() != before
        });
    }

    /// A process works on it from now on. What the last one did not finish waits again. When nothing waits, the user wants all of
    /// it once more.
    pub(super) fn begin(&self) {
        let mut queue = self.queue();
        let unfinished = queue.current.take();
        queue.waiting.extend(unfinished);
        if queue.waiting.is_empty() {
            queue.waiting.extend(self.done.borrow().keys().cloned());
        }
        queue.has_worker = true;
    }

    /// These did not work. They are tried again with the next change, or when the user wants it.
    pub(super) fn try_later(&self, repositories: Vec<PathBuf>) {
        self.queue().waiting.extend(repositories);
    }

    /// The next one, and how many wait after it. `first` goes before the others. With `None` the process has to end.
    pub(super) fn next(&self, first: Option<&Path>) -> Option<(PathBuf, usize)> {
        let mut queue = self.queue();
        let wanted = first.and_then(|first| queue.waiting.take(first));
        queue.current = wanted.or_else(|| queue.waiting.pop_first());
        queue.has_worker = queue.current.is_some();
        Some((queue.current.clone()?, queue.waiting.len()))
    }

    fn queue(&self) -> MutexGuard<'_, Queue> {
        self.queue.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
