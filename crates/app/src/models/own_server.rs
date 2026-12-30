//! A provider that the user adds: a server at home such as Ollama, one of a company, or any service with an API key.
//!
//! The user describes it, the settings keep it, and [`Connector`] makes something of it that the core can ask. Its key and
//! the values of its headers are not part of it: they are in the key store, like every other key.

use std::{collections::BTreeSet, sync::Arc};

use rusty_core::{
    models::{Integration, KeyPlace, KeyProvider, OwnServer as Server, ServerFormat, Transport},
    protocol::{CredentialName, Secret, Tokens},
};
use serde::{Deserialize, Serialize};

use crate::settings::Settings;

use super::ChosenModel;

use super::{providers::credential, Keys};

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
    /// The header for the key. Empty for the usual one.
    pub key_header: String,
    /// The names of more headers that it wants. Their values are in the key store, because some are secret.
    pub headers: Vec<String>,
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

/// What the user entered for a server and nobody may see.
#[derive(Default, Clone, PartialEq, Eq)]
pub struct ServerSecrets {
    pub key: KeyWish,
    /// The new values of headers, by their names. Others keep theirs.
    pub headers: Vec<(String, String)>,
    /// Headers that the server had, and that it has no more.
    pub dropped_headers: Vec<String>,
}

/// What happens to the saved key of a server.
#[derive(Default, Clone, PartialEq, Eq)]
pub enum KeyWish {
    /// Also right when there is none. The key store is not asked, so a server without a key works without one.
    #[default]
    Keep,
    Replace(String),
    Forget,
}

/// What people copy together with an address. Rusty adds it by itself.
const ADDED: [&str; 4] = ["/chat/completions", "/responses", "/messages", "/models"];

impl OwnServer {
    /// Without what is too much in the address.
    #[must_use]
    pub fn tidied(mut self) -> Self {
        let address = self.address.trim().trim_end_matches('/');
        let mut added = ADDED.iter();
        let base = added.find_map(|more| address.strip_suffix(more));
        self.address = base.unwrap_or(address).into();
        self
    }

    /// To forget the values of all its headers.
    pub fn nothing_left(&self) -> ServerSecrets {
        ServerSecrets {
            dropped_headers: self.headers.clone(),
            ..ServerSecrets::default()
        }
    }

    /// Whether there is something that most do not need.
    pub fn has_more(&self) -> bool {
        let is_usual = self.window.is_none()
            && self.model.is_empty()
            && self.key_header.is_empty()
            && self.headers.is_empty();
        !is_usual
    }

    /// Tells the user what is missing.
    pub fn check(&self) -> Result<(), String> {
        let address = self.address.trim();
        let host = ["http://", "https://"]
            .iter()
            .find_map(|start| address.strip_prefix(start));
        let is_name = |name: &str| {
            let is_good = |letter: char| letter.is_ascii_alphanumeric() || "-_".contains(letter);
            !name.is_empty() && name.chars().all(is_good)
        };
        let own_header = Some(&self.key_header).filter(|name| !name.is_empty());
        let mut names = self.headers.iter().chain(own_header);
        let wrong = names.find(|name| !is_name(name));
        if self.label.trim().is_empty() {
            Err("Give it a name.".into())
        } else if host.is_none_or(str::is_empty) {
            Err("The address begins with http:// or https://.".into())
        } else if let Some(name) = wrong {
            Err(format!(
                "“{name}” is no name of a header. It has only letters, digits and hyphens."
            ))
        } else {
            self.check_twice()
        }
    }

    /// Each header is sent once, also the one with the key.
    fn check_twice(&self) -> Result<(), String> {
        let key = self.needs_key.then(|| self.header_of_key().to_lowercase());
        let names = self.headers.iter().map(|name| name.to_lowercase());
        let mut seen: BTreeSet<_> = key.into_iter().collect();
        for name in names {
            if !seen.insert(name.clone()) {
                return Err(format!("The header “{name}” is there twice."));
            }
        }
        Ok(())
    }

    fn header_of_key(&self) -> &str {
        match (self.key_header.as_str(), self.speaks) {
            ("", Speaks::Messages) => "x-api-key",
            ("", _) => "authorization",
            (own, _) => own,
        }
    }

    /// The name of the value of a header, never the value.
    pub(crate) fn credential_of(&self, header: &str) -> CredentialName {
        let header = header.to_lowercase();
        CredentialName(format!("provider: {}, header: {header}", self.name))
    }
}

impl Keys {
    /// Keeps what the user entered for this server.
    pub(super) async fn keep(
        &self,
        server: &OwnServer,
        secrets: ServerSecrets,
    ) -> Result<(), String> {
        let key = credential(&server.name);
        match secrets.key {
            KeyWish::Keep => {}
            KeyWish::Replace(new) => self.save(&key, Secret::new(new)).await?,
            KeyWish::Forget => self.remove(&key).await?,
        }
        for (header, value) in secrets.headers {
            let name = server.credential_of(&header);
            self.save(&name, Secret::new(value)).await?;
        }
        for header in secrets.dropped_headers {
            self.remove(&server.credential_of(&header)).await?;
        }
        Ok(())
    }
}

impl Settings {
    /// The name for a new server.
    pub fn free_server_name(&self) -> String {
        free_name(&self.providers.own_servers)
    }

    /// Adds a server, or changes the one with its name. A new one has no name yet. The answer is its name.
    pub fn put_server(&mut self, mut server: OwnServer) -> String {
        let servers = &mut self.providers.own_servers;
        if server.name.is_empty() {
            server.name = free_name(servers);
        }
        let name = server.name.clone();
        match servers.iter_mut().find(|known| known.name == name) {
            Some(known) => *known = server,
            None => servers.push(server),
        }
        name
    }

    /// Forgets a server, and the picked models that it has.
    pub fn remove_server(&mut self, name: &str) {
        self.providers.own_servers.retain(|one| one.name != name);
        let is_of_it = |model: &ChosenModel| model.provider == name;
        self.model
            .take_if(|picked| picked.one().is_some_and(is_of_it));
        let wants = &mut self.intelligence;
        let levels = &mut wants.levels;
        for model in [
            &mut levels.light,
            &mut levels.standard,
            &mut levels.heavy,
            &mut wants.small_model,
        ] {
            model.take_if(|model| is_of_it(model));
        }
    }
}

fn free_name(servers: &[OwnServer]) -> String {
    let is_free = |name: &String| servers.iter().all(|known| known.name != *name);
    let mut names = (1..).map(|number| format!("own-{number}"));
    names.find(is_free).unwrap_or_default()
}

/// Makes what the core needs to reach a server of the user.
#[derive(Clone)]
pub struct Connector {
    pub network: Arc<dyn Transport>,
    pub keys: Arc<Keys>,
}

impl Connector {
    pub fn connect(&self, server: &OwnServer) -> Arc<dyn Integration> {
        let key = if !server.needs_key {
            KeyPlace::Nowhere
        } else if server.key_header.is_empty() && server.speaks != Speaks::Messages {
            KeyPlace::Bearer
        } else {
            KeyPlace::Header(server.header_of_key().into())
        };
        let headers = server.headers.iter();
        let headers = headers.map(|name| (name.clone(), server.credential_of(name)));
        let format = match server.speaks {
            Speaks::ChatCompletions => ServerFormat::ChatCompletions,
            Speaks::Responses => ServerFormat::Responses,
            Speaks::Messages => ServerFormat::Messages,
        };
        let described = Server {
            address: server.address.clone(),
            format,
            key,
            headers: headers.collect(),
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
