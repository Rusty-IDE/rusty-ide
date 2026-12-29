//! The account of Codex.

use std::sync::Arc;

use async_trait::async_trait;
use rusty_core::protocol::CredentialName;

use crate::models::Keys;

use super::{Account, Way, Who};

/// It is shared with the Codex program, which signs in.
pub struct CodexAccount {
    pub keys: Arc<Keys>,
    pub credential: CredentialName,
}

#[async_trait]
impl Account for CodexAccount {
    fn way(&self) -> Way<'_> {
        Way::Program("codex login")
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
