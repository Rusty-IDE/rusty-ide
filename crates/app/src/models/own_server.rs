//! A server of the user: a local one such as Ollama, or an address of a company.
//!
//! The user describes it, the settings keep it, and [`Connector`] makes something of it that the core can ask. Its key is not
//! part of it: that is in the key store, like every other one.

use std::sync::Arc;

use rusty_core::{
    models::{Integration, KeyPlace, KeyProvider, OwnServer as Server, ServerFormat, Transport},
    protocol::{CredentialName, Tokens},
};
use serde::{Deserialize, Serialize};

use crate::settings::Settings;

use super::Keys;

/// See the module. The names of the fields are also those in the settings file.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct OwnServer {
    /// Rusty's name of it. It never changes, because chats and keys belong to it.
    pub name: String,
    /// Its name for people.
    pub label: String,
    /// With the version, such as `http://localhost:11434/v1`.
    pub address: String,
    pub speaks: Speaks,
    /// Whether it wants an API key.
    pub needs_key: bool,
    /// How much its models can read, in tokens. `None` when the user does not know.
    pub window: Option<u64>,
    /// A model that it does not list. Often empty.
    pub model: String,
}

/// The language of a server.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Speaks {
    #[default]
    ChatCompletions,
    Responses,
    Messages,
}

/// A kind of server the user can pick, with what is usual for it.
pub struct ServerKind {
    pub label: &'static str,
    pub address: &'static str,
    pub speaks: Speaks,
}

/// Every kind. The first is the usual one.
pub static SERVER_KINDS: [ServerKind; 5] = [
    ServerKind {
        label: "Speaks like OpenAI",
        address: "http://localhost:8000/v1",
        speaks: Speaks::ChatCompletions,
    },
    ServerKind {
        label: "Ollama",
        address: "http://localhost:11434/v1",
        speaks: Speaks::ChatCompletions,
    },
    ServerKind {
        label: "vLLM",
        address: "http://localhost:8000/v1",
        speaks: Speaks::ChatCompletions,
    },
    ServerKind {
        label: "Speaks like OpenAI (Responses)",
        address: "https://",
        speaks: Speaks::Responses,
    },
    ServerKind {
        label: "Speaks like Anthropic",
        address: "https://",
        speaks: Speaks::Messages,
    },
];

impl OwnServer {
    /// Tells the user what is missing.
    pub fn check(&self) -> Result<(), String> {
        let address = self.address.trim();
        let host = ["http://", "https://"]
            .iter()
            .find_map(|start| address.strip_prefix(start));
        if self.label.trim().is_empty() {
            Err("Give it a name.".into())
        } else if host.is_none_or(str::is_empty) {
            Err("The address begins with http:// or https://.".into())
        } else {
            Ok(())
        }
    }
}

impl Settings {
    /// Adds a server, or changes the one with its name. A new one has no name yet. The answer is its name.
    pub fn put_server(&mut self, mut server: OwnServer) -> String {
        let servers = &mut self.providers.own_servers;
        if server.name.is_empty() {
            let is_free = |name: &String| servers.iter().all(|known| known.name != *name);
            let mut names = (1..).map(|number| format!("own-{number}"));
            server.name = names.find(is_free).unwrap_or_default();
        }
        let name = server.name.clone();
        match servers.iter_mut().find(|known| known.name == name) {
            Some(known) => *known = server,
            None => servers.push(server),
        }
        name
    }

    /// Forgets a server, and the chosen model when it is one of it.
    pub fn remove_server(&mut self, name: &str) {
        self.providers.own_servers.retain(|one| one.name != name);
        self.model.take_if(|model| model.provider == name);
    }
}

/// Makes what the core needs to reach a server of the user.
#[derive(Clone)]
pub struct Connector {
    pub network: Arc<dyn Transport>,
    pub keys: Arc<Keys>,
}

impl Connector {
    pub fn connect(&self, server: &OwnServer) -> Arc<dyn Integration> {
        let key = match (server.needs_key, server.speaks) {
            (false, _) => KeyPlace::Nowhere,
            (true, Speaks::Messages) => KeyPlace::Header("x-api-key".into()),
            (true, _) => KeyPlace::Bearer,
        };
        let format = match server.speaks {
            Speaks::ChatCompletions => ServerFormat::ChatCompletions,
            Speaks::Responses => ServerFormat::Responses,
            Speaks::Messages => ServerFormat::Messages,
        };
        let described = Server {
            address: server.address.clone(),
            format,
            key,
            headers: Vec::<(String, CredentialName)>::new(),
            window: server.window.map(Tokens),
            usual_window: None,
            longest_reply: None,
            efforts: Vec::new(),
        };
        let (network, keys) = (self.network.clone(), self.keys.clone());
        Arc::new(KeyProvider::own_server(
            &server.name,
            described,
            network,
            keys,
        ))
    }
}
