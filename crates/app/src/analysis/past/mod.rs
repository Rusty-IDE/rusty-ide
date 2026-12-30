//! How good the code was at commits of the past.
//!
//! # What it does
//! [`ScorePast`] is a process that gives scores to some commits, spread over the whole history (`choose.rs`), and `score.rs` does
//! it for one of them. [`Pasts`] holds the results.
//!
//! # Why it is built this way
//! - Git has every file of the past, so nothing has to be written down beforehand. The user sees the whole history at once.
//! - It works only when the user wants to see it, because the first time takes as long as several analyses.
//! - The scores are those for "easy to change": they come from the code alone. How often a file changed, or who used it, is not
//!   known for the past, so the other score could not be compared.
//! - The files of now get such a score, too. That of the analysis also depends on who uses a file.
//!
//! # Known weaknesses
//! - Only the commits of the current branch count. What was merged is one step.
//! - A renamed file is a new one, so it is not among those that got better or worse.

mod choose;
mod process;
mod score;
#[cfg(test)]
mod tests;

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

use rusty_code_health::trend::moves;
pub use rusty_code_health::trend::FileMove;
use serde::{Deserialize, Serialize};
use tokio::sync::watch;

pub use self::process::{ScorePast, PAST};

/// "Since then" begins so many seconds ago, when the history is as long: 30 days.
const A_MONTH: i64 = 30 * 24 * 60 * 60;

/// The past of one repository.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Past {
    /// How the scores were made. Others cannot be compared.
    made_with: String,
    /// The oldest one first.
    pub commits: Vec<Arc<PastScore>>,
    /// The files on the disk, when they were last looked at.
    #[serde(skip)]
    pub now: Arc<Scores>,
}

/// How good the code was at a commit.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PastScore {
    pub commit: String,
    /// In seconds since 1970.
    pub time: i64,
    /// Such as `3 Dec 2026`.
    pub day: String,
    pub scores: Scores,
}

/// How easy the code was to change.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Scores {
    /// Of all files together. `None` when there was no code yet.
    pub all: Option<f64>,
    /// Of each file, without the tests.
    files: BTreeMap<String, f64>,
}

/// What became of the files since a commit.
#[derive(Debug, Default, PartialEq)]
pub struct Since {
    pub worse: Vec<FileMove>,
    pub better: Vec<FileMove>,
}

impl Past {
    /// What the user is probably interested in: a month ago, or the first commit when all are newer.
    pub fn usual(&self) -> Option<&Arc<PastScore>> {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).ok()?;
        let month_ago = i64::try_from(now.as_secs()).ok()? - A_MONTH;
        let scored = || self.commits.iter().filter(|one| one.scores.all.is_some());
        let old = scored().rfind(|one| one.time <= month_ago);
        old.or_else(|| scored().next())
    }
}

impl Scores {
    /// The files that changed most since then, the biggest change first.
    pub fn since(&self, now: &Self) -> Since {
        let (worse, better) = moves(&self.files, &now.files);
        Since { worse, better }
    }
}

/// The past of each repository that somebody asked for. Cheap to share.
#[derive(Clone, Default)]
pub struct Pasts(watch::Sender<BTreeMap<PathBuf, Arc<Past>>>);

impl Pasts {
    /// Tells about every change.
    pub fn changes(&self) -> watch::Receiver<BTreeMap<PathBuf, Arc<Past>>> {
        self.0.subscribe()
    }

    fn of(&self, repository: &Path) -> Option<Arc<Past>> {
        self.0.borrow().get(repository).cloned()
    }

    fn tell(&self, repository: &Path, past: Arc<Past>) {
        self.0.send_modify(|all| {
            all.insert(repository.into(), past);
        });
    }
}
