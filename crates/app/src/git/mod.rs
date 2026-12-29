//! The Git repositories of a project.
//!
//! # What it does
//! A project is a folder, which often holds several repositories. All of them are found (`search.rs`) and kept in one list
//! (`repositories.rs`). `find.rs` fills it when the project is opened, and `follow.rs` keeps every one of them up to date, not
//! only the selected one. `program.rs` asks Git, and `status.rs` understands its answer.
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

mod find;
mod follow;
mod program;
mod repositories;
mod repository;
mod search;
mod status;
#[cfg(test)]
mod tests;

use std::path::Path;

use async_trait::async_trait;

pub use self::{
    find::FindRepositories,
    follow::FollowRepositories,
    repositories::{grouped, Repositories},
    repository::{Kind, Repository},
    status::{Head, Standing},
};
pub(crate) use program::GitProgram;

/// What Git can do with a repository. Every error is for the user.
#[async_trait]
pub trait Git: Send + Sync {
    /// How a repository is now. This changes nothing in it.
    async fn look(&self, repository: &Path) -> Result<Standing, String>;
}
