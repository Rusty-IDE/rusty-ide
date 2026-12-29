//! An account that is known by an API key.

use std::sync::Arc;

use async_trait::async_trait;
use rusty_core::protocol::{CredentialName, Secret};

use crate::models::Keys;

use super::{Account, TakesKey, Way, Who};

/// Its key is in the key store of the system.
pub struct KeyAccount {
    pub keys: Arc<Keys>,
    pub credential: CredentialName,
}

#[async_trait]
impl Account for KeyAccount {
    fn way(&self) -> Way<'_> {
        Way::Key(self)
    }

    async fn who(&self) -> Result<Who, String> {
        self.keys.who(&self.credential).await
    }

    async fn sign_out(&self) -> Result<(), String> {
        self.keys.remove(&self.credential).await
    }
}

#[async_trait]
impl TakesKey for KeyAccount {
    fn place(&self) -> &'static str {
        self.keys.place()
    }

    async fn save(&self, key: String) -> Result<(), String> {
        self.keys.save(&self.credential, Secret::new(key)).await
    }
}
