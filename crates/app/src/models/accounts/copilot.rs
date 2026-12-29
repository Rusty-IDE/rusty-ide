//! The account of GitHub Copilot.

use std::sync::Arc;

use async_trait::async_trait;
use rusty_core::{
    models::{Integration, Login},
    protocol::CredentialName,
};

use crate::models::Keys;

use super::{Account, InBrowser, Step, Way, Who};

/// The core signs in, with a code on GitHub's page. The tokens are in the key store of the system.
pub struct CopilotAccount {
    pub integration: Arc<dyn Integration>,
    pub keys: Arc<Keys>,
    pub credential: CredentialName,
}

impl CopilotAccount {
    fn login(&self) -> Result<&dyn Login, String> {
        let login = self.integration.login();
        login.ok_or_else(|| "The core cannot sign in to this provider.".into())
    }
}

#[async_trait]
impl Account for CopilotAccount {
    fn way(&self) -> Way<'_> {
        Way::Browser(self)
    }

    async fn who(&self) -> Result<Who, String> {
        let name = self.login()?.account(&self.credential).await;
        let name = name.map_err(|problem| problem.to_string())?;
        Ok(name.map_or(Who::Nobody, Who::Named))
    }

    async fn sign_out(&self) -> Result<(), String> {
        self.keys.remove(&self.credential).await
    }
}

#[async_trait]
impl InBrowser for CopilotAccount {
    async fn sign_in(&self, show: &(dyn Fn(Step) + Send + Sync)) -> Result<Who, String> {
        let show = |step: rusty_core::models::LoginStep| {
            show(Step {
                page: step.address,
                code: Some(step.code),
            });
        };
        let name = self.login()?.sign_in(&self.credential, &show).await;
        name.map(Who::Named).map_err(|problem| problem.to_string())
    }
}
