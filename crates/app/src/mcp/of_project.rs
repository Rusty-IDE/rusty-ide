//! The servers of one project, kept in the settings and connected by the core.

use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use async_trait::async_trait;
use rusty_core::{
    front_door::Core,
    protocol::{self, CredentialError, Credentials as _, Secret},
};
use tokio::sync::watch;

use crate::{
    models::{ConnectedModels, Keys},
    saved::Saved,
    settings::Settings,
    Threads,
};

use super::{Answer, Answered, Filled, McpServer, McpServers};

/// See the module. Cheap to share.
#[derive(Clone)]
pub struct ServersOfProject {
    core: Core,
    folder: PathBuf,
    settings: Arc<dyn Saved<Settings>>,
    keys: Arc<Keys>,
    threads: Threads,
    answers: Arc<watch::Sender<Answered>>,
}

impl ServersOfProject {
    /// `core` is that of the project in this folder.
    pub fn new(
        core: Core,
        folder: PathBuf,
        settings: Arc<dyn Saved<Settings>>,
        models: &ConnectedModels,
    ) -> Self {
        Self {
            core,
            folder,
            settings,
            keys: models.keys.clone(),
            threads: models.threads.clone(),
            answers: Arc::default(),
        }
    }

    /// The servers that a run may use.
    pub fn for_run(&self) -> Vec<protocol::McpServer> {
        let mut all = self.all();
        all.retain(|server| server.is_on);
        all.iter()
            .map(|server| server.for_core(&self.folder))
            .collect()
    }

    fn of(&self, project: &Path) -> Vec<McpServer> {
        let mut servers = self.settings.now().mcp_servers;
        servers.remove(project).unwrap_or_default()
    }

    fn find(&self, name: &str) -> Option<McpServer> {
        self.all().into_iter().find(|server| server.name == name)
    }

    fn change(&self, edit: impl FnOnce(&mut Vec<McpServer>)) -> Result<(), String> {
        self.settings.change(Box::new(|settings| {
            let servers = settings.mcp_servers.entry(self.folder.clone());
            let servers = servers.or_default();
            edit(servers);
            servers.sort_by(|one, other| one.name.cmp(&other.name));
        }))
    }

    /// Its program ends, once no run uses it.
    fn let_go(&self, name: &str) {
        self.core.close_mcp_server(name);
        self.answers
            .send_if_modified(|known| known.remove(name).is_some());
    }

    /// The new secrets go first, so that it works as soon as it is in the settings.
    async fn put_there(self, filled: Filled) -> Result<(), String> {
        let Filled { server, secrets } = filled;
        for (name, value) in secrets {
            let name = server.credential(&self.folder, &name);
            self.keys.save(&name, Secret::new(value)).await?;
        }
        let before = self.find(&server.name);
        let name = server.name.clone();
        self.change(|servers| {
            servers.retain(|known| known.name != server.name);
            servers.push(server.clone());
        })?;
        let old = before.iter().flat_map(|before| &before.secrets);
        for gone in old.filter(|name| !server.secrets.contains(name)) {
            let gone = server.credential(&self.folder, gone);
            self.keys.remove(&gone).await?;
        }
        self.ask(&name);
        Ok(())
    }

    async fn remove_there(self, name: String) -> Result<(), String> {
        let Some(server) = self.find(&name) else {
            return Ok(());
        };
        for secret in &server.secrets {
            let secret = server.credential(&self.folder, secret);
            self.keys.remove(&secret).await?;
        }
        self.change(|servers| servers.retain(|known| known.name != name))?;
        self.let_go(&name);
        Ok(())
    }

    async fn copy_there(self, other: PathBuf) -> Result<(), String> {
        for server in self.of(&other) {
            if self.find(&server.name).is_some() {
                continue;
            }
            let mut secrets = Vec::new();
            for name in &server.secrets {
                match self.keys.get(&server.credential(&other, name)).await {
                    Ok(value) => secrets.push((name.clone(), value.reveal().into())),
                    // The server says itself that it needs it.
                    Err(CredentialError::Missing(_)) => {}
                    Err(why) => return Err(why.to_string()),
                }
            }
            self.clone().put_there(Filled { server, secrets }).await?;
        }
        Ok(())
    }
}

#[async_trait]
impl McpServers for ServersOfProject {
    fn all(&self) -> Vec<McpServer> {
        self.of(&self.folder)
    }

    fn answers(&self) -> watch::Receiver<Answered> {
        self.answers.subscribe()
    }

    fn ask(&self, name: &str) {
        let Some(server) = self.find(name).filter(|server| server.is_on) else {
            return;
        };
        let set = |answers: &watch::Sender<Answered>, name: &str, answer| {
            answers.send_modify(|known| drop(known.insert(name.into(), answer)));
        };
        set(&self.answers, name, Answer::Waiting);
        let this = self.clone();
        self.threads.start(async move {
            let tools = this.core.mcp_tools(&server.for_core(&this.folder)).await;
            // The user may have changed it in the meantime. Then another answer comes.
            if this.find(&server.name).as_ref() == Some(&server) {
                let answer = tools.map_or_else(|why| Answer::Fails(why.0), Answer::Works);
                set(&this.answers, &server.name, answer);
            }
        });
    }

    async fn put(&self, filled: Filled) -> Result<(), String> {
        self.threads.run(self.clone().put_there(filled)).await
    }

    fn switch(&self, name: &str) -> Result<(), String> {
        self.change(|servers| {
            for server in servers.iter_mut().filter(|server| server.name == name) {
                server.is_on = !server.is_on;
            }
        })?;
        self.let_go(name);
        self.ask(name);
        Ok(())
    }

    async fn remove(&self, name: String) -> Result<(), String> {
        self.threads.run(self.clone().remove_there(name)).await
    }

    fn others(&self) -> Vec<PathBuf> {
        let all = self.settings.now().mcp_servers.into_iter();
        let others = all.filter(|(folder, servers)| *folder != self.folder && !servers.is_empty());
        others.map(|(folder, _)| folder).collect()
    }

    async fn copy_from(&self, other: PathBuf) -> Result<(), String> {
        self.threads.run(self.clone().copy_there(other)).await
    }
}
