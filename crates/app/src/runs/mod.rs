//! What the agent did, step by step.
//!
//! # What it does
//! A run is the work for one message. [`Runs`] lists them, and tells what happened in one of them. `with_core.rs` is the bridge
//! to the core and nothing else. `list.rs` makes a line of each run, with what its helpers used. `timeline/` turns the events of a
//! run and the entries of its chat into [`Step`]s, and `tokens.rs` adds up what the models used. `words.rs` writes numbers for people.
//!
//! # State it owns
//! None. The core saves the runs with their chats, and they are deleted with them.
//!
//! # Why it is built this way
//! - The window draws steps and their [`Section`]s, and does not know what kinds of events there are. So all the wording is here,
//!   and it is tested without a window.
//! - An event says when something happened, and an entry what was said. Neither is saved twice, so both are read here.
//!
//! # Known weaknesses
//! - A run that works is read again as a whole. Only one is looked at, and that takes a moment in the background.
//! - What smart search asked the small model is only known as a number of tokens.

mod list;
#[cfg(test)]
mod tests;
mod timeline;
mod tokens;
mod with_core;
pub mod words;

use async_trait::async_trait;

pub use rusty_core::protocol::RunId;

pub(crate) use self::with_core::CoreRuns;
pub use self::{
    list::{Ending, Filter, Listed, Run},
    timeline::{Content, How, Kind, Row, Section, Step, StepId, Timeline},
    tokens::{token_use, Day, ModelUse, Period, TokenUse, Use, Used},
};

/// The runs of a project.
#[async_trait]
pub trait Runs: Send + Sync {
    /// All of them, the last one first.
    async fn list(&self) -> Result<Listed, String>;

    /// What happened in one of them until now, with what its helpers did.
    async fn look(&self, run: &Run) -> Result<Timeline, String>;
}
