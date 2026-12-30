//! The Git repositories of a project.
//!
//! # What it does
//! A project is a folder, which often holds several repositories. All of them are found (`search.rs`) and kept in one list
//! (`repositories.rs`). `find.rs` fills it when the project is opened, and `follow.rs` keeps every one of them up to date, not
//! only the selected one. `order.rs` is what the user can have done, `with_program.rs` does it with the Git program
//! (`program.rs`), with `branches.rs`, `unfinished.rs`, `conflicts.rs` and `history.rs` for these. `status.rs` understands what that says about a repository.
//!
//! # State it owns
//! None. The list belongs to the project, and the selected repository is in the shared state.
//!
//! # Why it is built this way
//! - The Git of the user does the work. So sign-ins, hooks and settings are those the user has in a terminal.
//! - Finding repositories needs only a few small files, so it works at once and also without Git.
//!
//! # Known weaknesses
//! - What is around the opened folder is found, but not when it is the home folder of the user: it holds too much to look at
//!   again and again.

mod branches;
mod conflicts;
mod find;
mod follow;
mod history;
mod order;
mod parts;
mod past;
mod program;
mod repositories;
mod repository;
mod search;
mod status;
#[cfg(test)]
pub(crate) mod tests;
mod unfinished;
mod with_program;

use std::path::Path;

use async_trait::async_trait;

pub use self::{
    branches::Branch,
    conflicts::{Conflict, Side, Solution},
    find::FindRepositories,
    follow::FollowRepositories,
    history::{Commit, Undone},
    order::{carry_out, Order},
    parts::{joined, Part},
    past::{Moment, OldFile},
    repositories::{grouped, Looks, Repositories},
    repository::{Kind, Repository},
    status::{Change, Head, List, ListedFile, Standing},
    unfinished::Unfinished,
};
pub(crate) use with_program::GitProgram;

/// What Git can do with a repository. Every error is for the user.
#[async_trait]
pub trait Git: Send + Sync {
    /// How a repository is now. This changes nothing in it.
    async fn look(&self, repository: &Path) -> Result<Standing, String>;

    /// The lines that are different in a file, as Git writes them down.
    async fn lines(&self, repository: &Path, file: &ListedFile) -> Result<String, String>;

    /// Its branches, also those of the other side.
    async fn branches(&self, repository: &Path) -> Result<Vec<Branch>, String>;

    /// The newest commits of a branch, or of the current one, but not more than this many.
    async fn commits(
        &self,
        repository: &Path,
        branch: Option<&str>,
        most: usize,
    ) -> Result<Vec<Commit>, String>;

    /// The lines that a commit has changed, as Git writes them down.
    async fn commit(&self, repository: &Path, id: &str) -> Result<String, String>;

    /// A file as it was at the last commit. `None` when it was not there.
    async fn committed(&self, repository: &Path, path: &str) -> Result<Option<Vec<u8>>, String>;

    /// The commits that brought the current branch to where it is, the oldest first.
    async fn moments(&self, repository: &Path) -> Result<Vec<Moment>, String>;

    /// All files as they were at a commit.
    async fn files_at(&self, repository: &Path, commit: &str) -> Result<Vec<OldFile>, String>;

    /// What was in some of these files, by the names of their contents, in the same order.
    async fn contents(&self, repository: &Path, names: &[&str]) -> Result<Vec<Vec<u8>>, String>;

    /// What does not fit together in a file. `None` when that is solved.
    async fn conflict(&self, repository: &Path, path: &str) -> Result<Option<Conflict>, String>;

    /// Does something. It goes on when nobody waits for it any more.
    async fn run(&self, repository: &Path, order: Order) -> Result<(), String>;
}
