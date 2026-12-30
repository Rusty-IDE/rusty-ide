//! A server as the settings keep it.

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    time::Duration,
};

use rusty_core::protocol::{self, CredentialName, McpConnection};
use serde::{Deserialize, Serialize};

/// How long a call of a tool may take.
const PATIENCE: Duration = Duration::from_secs(120);

/// The servers of every project, by its folder.
pub type ByProject = BTreeMap<PathBuf, Vec<McpServer>>;

/// See the module. The names of the fields are also those in the settings file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct McpServer {
    /// Its name for the user and the agent. It never changes, because its secrets are kept under it.
    pub name: String,
    /// Whether the agent gets its tools.
    pub is_on: bool,
    pub reach: Reach,
    /// The names of its variables or headers. Their values are in the key store.
    pub secrets: Vec<String>,
    /// The name of the form it was made with, and what the user answered there, except what is secret.
    pub form: String,
    pub answers: BTreeMap<String, String>,
}

/// How a server is reached.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reach {
    /// By starting a program in the folder of the project.
    Program {
        program: String,
        arguments: Vec<String>,
    },
    /// At an address on the web.
    Address(String),
}

impl Reach {
    /// For the user, in a line.
    pub fn label(&self) -> String {
        match self {
            Self::Program { program, arguments } => {
                let words = std::iter::once(program).chain(arguments);
                words.map(String::as_str).collect::<Vec<_>>().join(" ")
            }
            Self::Address(address) => address.clone(),
        }
    }
}

impl McpServer {
    /// The name under which a secret is kept, never the secret. All projects share the key store.
    pub(super) fn credential(&self, project: &Path, secret: &str) -> CredentialName {
        let (project, server) = (project.display(), &self.name);
        CredentialName(format!("mcp: {project}: {server}: {secret}"))
    }

    /// The server in the words of the core.
    pub(super) fn for_core(&self, project: &Path) -> protocol::McpServer {
        let connection = match self.reach.clone() {
            Reach::Program { program, arguments } => McpConnection::Program { program, arguments },
            Reach::Address(url) => McpConnection::Address { url },
        };
        let secrets = self.secrets.iter();
        let credentials = secrets.map(|name| (name.clone(), self.credential(project, name)));
        protocol::McpServer {
            name: self.name.clone(),
            connection,
            credentials: credentials.collect(),
            answers_within: PATIENCE,
        }
    }
}
