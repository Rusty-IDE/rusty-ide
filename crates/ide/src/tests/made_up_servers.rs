//! MCP servers that are only here. Each has one tool, except those called `broken`.

use std::{path::PathBuf, sync::Mutex};

use async_trait::async_trait;
use rusty_app::mcp::{Answer, Answered, Filled, McpServer, McpServers, OfferedTool};
use tokio::sync::watch;

#[derive(Default)]
pub struct MadeUpServers {
    pub all: Mutex<Vec<McpServer>>,
    /// What the user entered, each time.
    pub kept: Mutex<Vec<Vec<(String, String)>>>,
    answers: watch::Sender<Answered>,
}

#[async_trait]
impl McpServers for MadeUpServers {
    fn all(&self) -> Vec<McpServer> {
        self.all.lock().unwrap().clone()
    }

    fn answers(&self) -> watch::Receiver<Answered> {
        self.answers.subscribe()
    }

    fn ask(&self, name: &str) {
        let answer = if name == "broken" {
            Answer::Fails("it is broken".into())
        } else {
            Answer::Works(vec![OfferedTool {
                name: "look".into(),
                about: "Looks.\nIn detail.".into(),
                only_reads: true,
            }])
        };
        self.answers
            .send_modify(|known| drop(known.insert(name.into(), answer)));
    }

    async fn put(&self, filled: Filled) -> Result<(), String> {
        let name = filled.server.name.clone();
        let mut all = self.all.lock().unwrap();
        all.retain(|server| server.name != name);
        all.push(filled.server);
        drop(all);
        self.kept.lock().unwrap().push(filled.secrets);
        self.ask(&name);
        Ok(())
    }

    fn switch(&self, name: &str) -> Result<(), String> {
        let mut all = self.all.lock().unwrap();
        for server in all.iter_mut().filter(|server| server.name == name) {
            server.is_on = !server.is_on;
        }
        drop(all);
        self.answers.send_modify(|_| {});
        Ok(())
    }

    async fn remove(&self, name: String) -> Result<(), String> {
        self.all
            .lock()
            .unwrap()
            .retain(|server| server.name != name);
        self.answers.send_modify(|known| drop(known.remove(&name)));
        Ok(())
    }

    fn others(&self) -> Vec<PathBuf> {
        vec!["/work/other".into()]
    }

    async fn copy_from(&self, _: PathBuf) -> Result<(), String> {
        Ok(())
    }
}
