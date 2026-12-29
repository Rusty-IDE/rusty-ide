//! Hears from the system which files change.

use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};

use notify::{recommended_watcher, Event, EventKind, RecursiveMode, Watcher as _};

/// More changes than this at once are not told one by one.
const MOST: usize = 5000;

/// Watches folders.
pub trait Watcher: Send + Sync {
    /// Tells what changes in a folder and all folders in it, until the result is dropped. The error is for the user.
    fn watch(&self, folder: &Path, tell: Tell) -> Result<Box<dyn Send>, String>;
}

/// Is called for every change, on any thread.
pub type Tell = Box<dyn Fn(Changed) + Send>;

/// What is different on the disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Changed {
    /// These files or folders were made, changed or deleted.
    These(BTreeSet<PathBuf>),
    /// There were too many changes to know.
    Anything,
}

impl Default for Changed {
    /// Nothing.
    fn default() -> Self {
        Self::These(BTreeSet::new())
    }
}

impl Changed {
    /// Whether this may be different now.
    pub fn has(&self, path: &Path) -> bool {
        match self {
            // A folder that moved took everything in it along.
            Self::These(paths) => path.ancestors().any(|path| paths.contains(path)),
            Self::Anything => true,
        }
    }

    /// Whether something in this folder was made, changed or deleted.
    pub fn is_in(&self, folder: &Path) -> bool {
        match self {
            Self::These(paths) => paths.iter().any(|path| path.parent() == Some(folder)),
            Self::Anything => true,
        }
    }

    /// Whether something in this folder or in a folder of it was made, changed or deleted.
    pub fn is_below(&self, folder: &Path) -> bool {
        match self {
            Self::These(paths) => paths.iter().any(|path| path.starts_with(folder)),
            Self::Anything => true,
        }
    }

    /// Puts both together.
    pub fn add(&mut self, other: Self) {
        match (&mut *self, other) {
            (Self::These(all), Self::These(more)) if all.len() + more.len() <= MOST => {
                all.extend(more);
            }
            _ => *self = Self::Anything,
        }
    }
}

/// Asks the system.
pub struct SystemWatcher;

impl Watcher for SystemWatcher {
    fn watch(&self, folder: &Path, tell: Tell) -> Result<Box<dyn Send>, String> {
        let hear = move |event: notify::Result<Event>| match event {
            Ok(event) if event.need_rescan() => tell(Changed::Anything),
            Ok(event) if matches!(event.kind, EventKind::Access(_)) => {}
            Ok(event) => {
                let paths: BTreeSet<_> = event
                    .paths
                    .into_iter()
                    .filter(|path| matters(path))
                    .collect();
                if !paths.is_empty() {
                    tell(Changed::These(paths));
                }
            }
            Err(_) => tell(Changed::Anything),
        };
        let watcher = recommended_watcher(hear);
        let watching = watcher.and_then(|mut watcher| {
            watcher.watch(folder, RecursiveMode::Recursive)?;
            Ok(watcher)
        });
        let watching =
            watching.map_err(|why| format!("Changes of files are not noticed: {why}"))?;
        Ok(Box::new(watching))
    }
}

/// Whether this can make a difference to anybody. Git writes a lot that only Git reads: the content of commits, its log, and
/// files that say that it is busy.
fn matters(path: &Path) -> bool {
    let mut in_git = path.iter().skip_while(|part| *part != ".git");
    let is_busy = in_git.next().is_some() && path.extension().is_some_and(|end| end == "lock");
    !is_busy && !in_git.any(|part| part == "objects" || part == "logs")
}
