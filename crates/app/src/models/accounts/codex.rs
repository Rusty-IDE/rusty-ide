//! The account of Codex.

use std::{path::Path, sync::Arc};

use async_trait::async_trait;
use rusty_core::protocol::CredentialName;

use crate::{
    models::Keys,
    processes::SignsOfLife,
    programs::{Program, Programs},
};

use super::{codex_login, Account, InBrowser, Step, Way, Who};

/// The Codex program signs in, and keeps the sign-in in its own file. So a user of that program is already signed in here.
/// After that Rusty does not need it.
pub struct CodexAccount {
    pub keys: Arc<Keys>,
    pub credential: CredentialName,
    pub program: CodexProgram,
}

/// Where the Codex program comes from.
#[derive(Clone)]
pub struct CodexProgram {
    pub programs: Arc<dyn Programs>,
    pub program: &'static Program,
}

#[async_trait]
impl Account for CodexAccount {
    fn way(&self) -> Way<'_> {
        Way::Browser(self)
    }

    async fn who(&self) -> Result<Who, String> {
        self.keys.who(&self.credential).await
    }

    async fn sign_out(&self) -> Result<(), String> {
        self.keys.remove(&self.credential).await
    }

    fn sign_out_also(&self) -> Option<&'static str> {
        Some("The Codex program on this computer uses the same sign-in, so it is signed out as well.")
    }
}

#[async_trait]
impl InBrowser for CodexAccount {
    fn needs(&self) -> Option<&'static Program> {
        let CodexProgram { programs, program } = &self.program;
        programs.find(program).is_none().then_some(*program)
    }

    async fn download(&self, signs: &SignsOfLife) -> Result<(), String> {
        let CodexProgram { programs, program } = &self.program;
        programs.download(program, signs).await
    }

    async fn sign_in(&self, show: &(dyn Fn(Step) + Send + Sync)) -> Result<Who, String> {
        let CodexProgram { programs, program } = &self.program;
        let file = programs.find(program);
        let file = file.ok_or("The Codex program is not there, and it signs in.")?;
        let home: &Path = self.keys.codex_folder();
        codex_login::run(&file, home, show).await?;
        match self.who().await? {
            Who::Nobody => Err("The Codex program ended, but nobody is signed in.".into()),
            who => Ok(who),
        }
    }
}
