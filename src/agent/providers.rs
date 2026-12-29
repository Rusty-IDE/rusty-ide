//! Where models come from.

use std::sync::Arc;

use rusty_core::{
    models::{Codex, Integration, KeyProvider, Transport},
    protocol::{CredentialName, IntegrationName, SystemClock},
};

use super::keys::{Keys, CODEX};

/// A provider the user can pick.
#[derive(Debug, PartialEq, Eq)]
pub struct Provider {
    /// Its name for people.
    pub label: &'static str,
    /// The core's name of it, which is also saved in the settings.
    pub name: &'static str,
    /// How it knows the user.
    pub sign_in: SignIn,
}

/// How a provider knows the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignIn {
    /// With an API key.
    Key,
    /// With the sign-in of the Codex program.
    Codex,
}

/// Every provider, in the order to show them.
pub const PROVIDERS: [Provider; 7] = [
    Provider {
        label: "Codex",
        name: "codex",
        sign_in: SignIn::Codex,
    },
    with_key("OpenRouter", "openrouter"),
    with_key("OpenAI", "openai"),
    with_key("Anthropic", "anthropic"),
    with_key("Mistral", "mistral"),
    with_key("OpenCode Zen", "opencode"),
    with_key("OpenCode Go", "opencode-go"),
];

const fn with_key(label: &'static str, name: &'static str) -> Provider {
    let sign_in = SignIn::Key;
    Provider {
        label,
        name,
        sign_in,
    }
}

impl Provider {
    /// The one with this name. `None` for one that an older or newer version of the app saved.
    pub fn named(name: &str) -> Option<&'static Self> {
        PROVIDERS.iter().find(|provider| provider.name == name)
    }

    pub(super) fn integration(&self) -> IntegrationName {
        IntegrationName(self.name.into())
    }

    /// The name of its key or sign-in, never the secret.
    pub(super) fn credential(&self) -> CredentialName {
        CredentialName(match self.sign_in {
            SignIn::Key => format!("provider: {}", self.name),
            SignIn::Codex => CODEX.into(),
        })
    }

    pub(super) fn how_to_sign_in(&self) -> &'static str {
        match self.sign_in {
            SignIn::Key => "Enter an API key to see the models.",
            SignIn::Codex => {
                "Sign in with the Codex program first: run `codex login` in a terminal."
            }
        }
    }
}

/// What the core needs to reach them.
pub fn integrations(network: &Arc<dyn Transport>, keys: &Arc<Keys>) -> Vec<Arc<dyn Integration>> {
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
    let mut all: Vec<Arc<dyn Integration>> = vec![Arc::new(codex)];
    all.extend(with_key.map(|provider| Arc::new(provider) as Arc<dyn Integration>));
    all
}
