//! Every provider, and what the core needs to reach it.

use std::sync::Arc;

use rusty_core::{
    models::{Codex, Copilot, Integration, KeyProvider, Transport},
    protocol::{CredentialName, IntegrationName, SystemClock},
};

use super::{
    accounts::{Account, CodexAccount, CodexProgram, CopilotAccount, KeyAccount},
    keys::{Keys, CODEX, COPILOT},
};

/// The public name of Rusty at GitHub. It is no secret.
const RUSTY_AT_GITHUB: &str = "Ov23lizsRELuLmdWib8K";

/// The GitHub of everyone who has none of their company.
const GITHUB: &str = "github.com";

/// A provider the user can pick.
#[derive(Debug, PartialEq, Eq)]
pub struct Provider {
    /// Its name for people.
    pub label: &'static str,
    /// The core's name of it, which is also saved in the settings.
    pub name: &'static str,
}

/// See [`super::Models::providers`].
pub static PROVIDERS: [Provider; 8] = [
    provider("Codex", "codex"),
    provider("GitHub Copilot", "copilot"),
    provider("OpenRouter", "openrouter"),
    provider("OpenAI", "openai"),
    provider("Anthropic", "anthropic"),
    provider("Mistral", "mistral"),
    provider("OpenCode Zen", "opencode"),
    provider("OpenCode Go", "opencode-go"),
];

const fn provider(label: &'static str, name: &'static str) -> Provider {
    Provider { label, name }
}

impl Provider {
    pub(crate) fn integration(&self) -> IntegrationName {
        IntegrationName(self.name.into())
    }

    /// The name of its key or sign-in, never the secret.
    pub(crate) fn credential(&self) -> CredentialName {
        CredentialName(match self.name {
            "codex" => CODEX.into(),
            "copilot" => COPILOT.into(),
            name => format!("provider: {name}"),
        })
    }

    /// Picks how it knows the user. The core signs in to Copilot.
    pub(super) fn account(
        &self,
        copilot: Arc<dyn Integration>,
        codex: CodexProgram,
        keys: Arc<Keys>,
    ) -> Arc<dyn Account> {
        let credential = self.credential();
        match self.name {
            "codex" => Arc::new(CodexAccount {
                keys,
                credential,
                program: codex,
            }),
            "copilot" => Arc::new(CopilotAccount {
                integration: copilot,
                keys,
                credential,
            }),
            _ => Arc::new(KeyAccount { keys, credential }),
        }
    }
}

/// GitHub Copilot, for the GitHub of a company or for everyone's when there is none.
pub fn copilot(
    network: &Arc<dyn Transport>,
    keys: &Arc<Keys>,
    company: &str,
) -> Result<Arc<dyn Integration>, String> {
    let host = Some(company.trim()).filter(|host| !host.is_empty());
    let (host, clock) = (host.unwrap_or(GITHUB), Arc::new(SystemClock));
    let copilot = Copilot::new(host, RUSTY_AT_GITHUB, network.clone(), keys.clone(), clock);
    let copilot = copilot.map_err(|problem| format!("GitHub Copilot: {problem}"))?;
    Ok(Arc::new(copilot))
}

/// What the core needs to reach them.
pub fn integrations(
    network: &Arc<dyn Transport>,
    keys: &Arc<Keys>,
    copilot: Arc<dyn Integration>,
) -> Vec<Arc<dyn Integration>> {
    let with_key = [
        KeyProvider::openrouter,
        KeyProvider::openai,
        KeyProvider::anthropic,
        KeyProvider::mistral,
        KeyProvider::opencode_zen,
        KeyProvider::opencode_go,
    ];
    let with_key = with_key.map(|provider| provider(network.clone(), keys.clone()));
    let codex = Codex::new(network.clone(), keys.clone(), Arc::new(SystemClock));
    let mut all: Vec<Arc<dyn Integration>> = vec![Arc::new(codex), copilot];
    all.extend(with_key.map(|provider| Arc::new(provider) as Arc<dyn Integration>));
    all
}
