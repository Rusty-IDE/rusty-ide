//! Every provider, and what the core needs to reach it.

use std::sync::Arc;

use rusty_core::{
    models::{Codex, Copilot, Integration, KeyProvider, Transport},
    protocol::{CredentialName, IntegrationName, SystemClock},
};

use super::{
    accounts::{Account, CodexAccount, CodexProgram, CopilotAccount, KeyAccount, NoAccount},
    keys::{Keys, CODEX, COPILOT},
    own_server::OwnServer,
};

/// The public name of Rusty at GitHub. It is no secret.
const RUSTY_AT_GITHUB: &str = "Ov23lizsRELuLmdWib8K";

/// The GitHub of everyone who has none of their company.
const GITHUB: &str = "github.com";

/// A provider the user can pick.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Provider {
    /// Its name for people.
    pub label: String,
    /// The core's name of it, which is also saved in the settings.
    pub name: String,
    /// What it is, in a few words.
    pub about: String,
    /// What the user should know to use it.
    pub guide: &'static str,
    /// How the user described it, when it is a server of the user.
    pub server: Option<OwnServer>,
}

/// One that Rusty knows by itself.
struct BuiltIn {
    label: &'static str,
    name: &'static str,
    about: &'static str,
    guide: &'static str,
}

/// In the order to show them.
const BUILT_IN: [BuiltIn; 8] = [
    BuiltIn {
        label: "Codex",
        name: "codex",
        about: "Your ChatGPT subscription",
        guide: "You sign in at OpenAI in the browser. Rusty keeps its own sign-in, so it needs no Codex on this computer, and \
                leaves one that is there alone. Which models you can use depends on your subscription.",
    },
    BuiltIn {
        label: "GitHub Copilot",
        name: "copilot",
        about: "Your Copilot subscription",
        guide: "You sign in at GitHub with a code in the browser, also when you are signed in to Copilot elsewhere. Which models \
                you can use, and how often, depends on your subscription and on the rules of your company.",
    },
    BuiltIn {
        label: "OpenRouter",
        name: "openrouter",
        about: "Models of many providers with one key",
        guide: "You make a key at openrouter.ai and pay there by use. It lists its models to everyone, so a wrong key is only \
                noticed with the first message.",
    },
    BuiltIn {
        label: "OpenAI",
        name: "openai",
        about: "The API of OpenAI, paid by use",
        guide: "You make a key at platform.openai.com and pay there by use. A ChatGPT subscription does not count here: for \
                that, use Codex.",
    },
    BuiltIn {
        label: "Anthropic",
        name: "anthropic",
        about: "The API of Anthropic, paid by use",
        guide: "You make a key at console.anthropic.com and pay there by use. A Claude subscription does not count here.",
    },
    BuiltIn {
        label: "Mistral",
        name: "mistral",
        about: "The API of Mistral, paid by use",
        guide: "You make a key at console.mistral.ai and pay there by use.",
    },
    BuiltIn {
        label: "OpenCode Zen",
        name: "opencode",
        about: "Models picked by OpenCode, paid by use",
        guide: "You make a key at opencode.ai. OpenCode Go is a subscription of its own, with its own line here.",
    },
    BuiltIn {
        label: "OpenCode Go",
        name: "opencode-go",
        about: "The subscription of OpenCode",
        guide: "You make a key at opencode.ai. It counts for the subscription, not for OpenCode Zen.",
    },
];

const OWN_SERVER_GUIDE: &str =
    "A provider that you added yourself. Many do not tell how much their models can read. \
     Write that down as the context window, or Rusty takes a careful guess.";

/// Every provider: those Rusty knows, and then the servers of the user.
pub fn all(own: Vec<OwnServer>) -> Vec<Provider> {
    let built_in = BUILT_IN.iter().map(|known| Provider {
        label: known.label.into(),
        name: known.name.into(),
        about: known.about.into(),
        guide: known.guide,
        server: None,
    });
    let own = own.into_iter().map(|server| Provider {
        label: server.label.clone(),
        name: server.name.clone(),
        about: server.address.clone(),
        guide: OWN_SERVER_GUIDE,
        server: Some(server),
    });
    built_in.chain(own).collect()
}

impl Provider {
    /// Where the provider shows how much is used.
    pub fn usage_page(&self) -> Option<&'static str> {
        match self.name.as_str() {
            "codex" => Some("https://chatgpt.com/codex/settings/usage"),
            "copilot" => Some("https://github.com/settings/copilot"),
            _ => None,
        }
    }

    pub(crate) fn integration(&self) -> IntegrationName {
        IntegrationName(self.name.clone())
    }

    /// The name of its key or sign-in, never the secret.
    pub(crate) fn credential(&self) -> CredentialName {
        credential(&self.name)
    }

    /// Picks how it knows the user. The core signs in to Copilot.
    pub(super) fn account(
        &self,
        copilot: Arc<dyn Integration>,
        codex: CodexProgram,
        keys: Arc<Keys>,
    ) -> Arc<dyn Account> {
        let credential = self.credential();
        if self.server.as_ref().is_some_and(|own| !own.needs_key) {
            return Arc::new(NoAccount);
        }
        match self.name.as_str() {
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

/// The name of the key or sign-in of the provider with this name.
pub fn credential(provider: &str) -> CredentialName {
    CredentialName(match provider {
        "codex" => CODEX.into(),
        "copilot" => COPILOT.into(),
        name => format!("provider: {name}"),
    })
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

/// What the core needs to reach those that Rusty knows by itself.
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
