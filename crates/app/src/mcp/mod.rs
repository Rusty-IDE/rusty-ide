//! The MCP servers of a project: outside programs that give the agent more tools, such as one for Jira.
//!
//! - `server.rs` is a server as the settings keep it.
//! - [`FORMS`] are the ways to set one up. Each is a file in `forms/`.
//! - `of_project.rs` keeps the servers of one project, and asks them for their tools.
//!
//! # Why it is built this way
//! - Every project has its own, because each works with other accounts.
//! - All variables and headers go to the key store, because nobody can tell which ones are secret.
//! - A server is asked for its tools with the connection that the next message uses, so what the user sees is what the agent gets.
//!
//! # Known weaknesses
//! - Each server that is on is started when the user opens the page, also when no chat needs it.
//! - A server cannot get another name, because its secrets are kept under it.

mod forms;
mod of_project;
mod server;

use std::{collections::BTreeMap, path::PathBuf};

use async_trait::async_trait;
use tokio::sync::watch;

pub use rusty_core::protocol::OfferedTool;

pub use self::{
    forms::{Draft, Filled, Form, Kind as QuestionKind, Question, FORMS},
    server::{McpServer, Reach},
};
pub(crate) use self::{of_project::ServersOfProject, server::ByProject};

/// What is known about the servers, by their names. One that is off, or that nobody asked yet, is missing.
pub type Answered = BTreeMap<String, Answer>;

/// What came of asking a server for its tools.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    /// It was asked and did not answer yet.
    Waiting,
    Works(Vec<OfferedTool>),
    /// Why it does not work, for the user.
    Fails(String),
}

/// The servers of a project. The page follows the settings to see which there are.
#[async_trait]
pub trait McpServers: Send + Sync {
    /// All of them, by name.
    fn all(&self) -> Vec<McpServer>;

    /// Tells what is known about them.
    fn answers(&self) -> watch::Receiver<Answered>;

    /// Asks a server for its tools. The answer comes with [`McpServers::answers`].
    fn ask(&self, name: &str);

    /// Adds a server, or changes the one with its name, and asks it. The error is for the user.
    async fn put(&self, filled: Filled) -> Result<(), String>;

    /// Turns a server on, or off when it is on.
    fn switch(&self, name: &str) -> Result<(), String>;

    /// Forgets a server and its secrets.
    async fn remove(&self, name: String) -> Result<(), String>;

    /// The other projects that have servers.
    fn others(&self) -> Vec<PathBuf>;

    /// Takes over the servers of another project, with their secrets. A server that has a known name is left out.
    async fn copy_from(&self, other: PathBuf) -> Result<(), String>;

    /// Asks every server that is on and that nobody asked yet.
    fn ask_new(&self) {
        let known = self.answers().borrow().clone();
        for server in self.all() {
            if server.is_on && !known.contains_key(&server.name) {
                self.ask(&server.name);
            }
        }
    }
}
