//! A server that asks nobody who they are.

use async_trait::async_trait;

use super::{Account, Way, Who};

/// Everyone may use it.
pub struct NoAccount;

#[async_trait]
impl Account for NoAccount {
    fn way(&self) -> Way<'_> {
        Way::Open
    }

    async fn who(&self) -> Result<Who, String> {
        Ok(Who::Somebody)
    }

    async fn sign_out(&self) -> Result<(), String> {
        Ok(())
    }
}
