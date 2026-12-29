//! The connection to the core, the crate `rusty-core`.
//!
//! # What it does
//! [`Agents`] opens a [`Project`], and a project has chats that the agent works in. `runs.rs` starts a run and tells its chat
//! what happens, and `user.rs` asks the user. `providers.rs` says where models come from, `keys.rs` holds the API keys, and
//! `codex_sign_in.rs` reads the sign-in of Codex.
//!
//! # State it owns
//! The threads the core works on, and the keys. Chats are saved by the core, in `.rusty/chats/chats.db` of the project.
//!
//! # Why it is built this way
//! It is a bridge and nothing else, and it knows nothing about windows. So it can be tested without one, and the core can
//! be used in the same way by another app.
//!
//! The core needs the threads of Tokio, and the window has its own. Work for the core therefore always goes through
//! [`Project`], which hands it over.
//!
//! # Known weaknesses
//! - When the app quits, a run that works breaks off. The core closes it the next time the project is opened.

mod codex_sign_in;
mod keys;
mod providers;
mod runs;
mod rusty_folder;
#[cfg(test)]
pub mod tests;
mod user;
mod user_path;

use std::{
    future::Future,
    path::{Path, PathBuf},
    sync::Arc,
};

use rusty_core::{
    front_door::{Core, CoreBuilder, OpenChat, Stores},
    models::{Freshness, Http, ModelList, Transport},
    protocol::{ConversationId, ModelError, Secret, SystemClock},
    storage::Database,
    tools::WorkspaceFolder,
    web::{ExaWithoutKey, WebTools},
};
use tokio::runtime::{Handle, Runtime};

use self::{codex_sign_in::CodexSignIn, keys::Keys, user::User};

pub use self::{
    providers::{Provider, SignIn, PROVIDERS},
    runs::{Heard, Work},
    user::{Asked, Request},
};
pub use rusty_core::context::conversation::ChatSummary;

/// Opens projects. The app has one.
pub struct Agents {
    threads: Runtime,
    network: Arc<dyn Transport>,
    keys: Arc<Keys>,
}

impl Agents {
    /// With the real network, and the keys of this computer's user.
    pub fn new() -> Result<Self, String> {
        let network = Http::new().map_err(|problem| format!("there is no network: {problem:?}"))?;
        let keys = Keys::new(Box::new(keys::Keychain), CodexSignIn::default());
        Self::with(Arc::new(network), keys)
    }

    fn with(network: Arc<dyn Transport>, keys: Keys) -> Result<Self, String> {
        let threads = Runtime::new().map_err(|problem| problem.to_string())?;
        Ok(Self {
            threads,
            network,
            keys: Arc::new(keys),
        })
    }

    /// Opens a folder. It asks the user's shell where programs are, so it can take a moment.
    pub fn open(&self, folder: PathBuf) -> impl Future<Output = Result<Project, String>> {
        let (network, keys) = (self.network.clone(), self.keys.clone());
        let threads = self.threads.handle().clone();
        let opened = threads.clone().spawn_blocking(move || {
            let user = Arc::new(User::default());
            let core = open_core(&folder, &network, &keys, user.clone())?;
            Ok(Project {
                folder,
                core,
                user,
                keys,
                threads,
            })
        });
        async { opened.await.map_err(|problem| problem.to_string())? }
    }
}

fn open_core(
    folder: &Path,
    network: &Arc<dyn Transport>,
    keys: &Arc<Keys>,
    user: Arc<User>,
) -> Result<Core, String> {
    if !folder.is_dir() {
        return Err(format!("{} is no folder.", folder.display()));
    }
    let file = folder.join(".rusty/chats/chats.db");
    let database = Database::open(&file, Arc::new(SystemClock)).map_err(|e| e.to_string())?;
    rusty_folder::keep_chats_out_of_git(folder).map_err(|e| e.to_string())?;
    let search_path = user_path::user_path().map(Into::into);
    let workspace = WorkspaceFolder::new(folder, search_path).map_err(|e| e.to_string())?;
    let web = WebTools::new(vec![Arc::new(ExaWithoutKey {
        network: network.clone(),
    })]);
    let builder = CoreBuilder::new(user, keys.clone(), Stores::from(database), workspace);
    let builder = providers::integrations(network, keys)
        .into_iter()
        .fold(builder.tools(Arc::new(web)), CoreBuilder::integration);
    builder.build().map_err(|e| e.to_string())
}

/// An open folder. Cheap to share.
#[derive(Clone)]
pub struct Project {
    folder: PathBuf,
    core: Core,
    user: Arc<User>,
    keys: Arc<Keys>,
    threads: Handle,
}

impl Project {
    /// Where it is.
    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// Its chats, the one used last first.
    pub fn chats(&self) -> impl Future<Output = Result<Vec<ChatSummary>, String>> {
        let core = self.core.clone();
        self.does(async move { core.chats().await.map_err(|e| e.to_string()) })
    }

    /// One chat, to show it.
    pub fn chat(&self, chat: ConversationId) -> impl Future<Output = Result<OpenChat, String>> {
        let core = self.core.clone();
        self.does(async move { core.chat(chat).await.map_err(|e| e.to_string()) })
    }

    /// The models of a provider that the user can use.
    pub fn models(
        &self,
        provider: &'static Provider,
    ) -> impl Future<Output = Result<ModelList, String>> {
        let core = self.core.clone();
        self.does(async move {
            let (name, credential) = (provider.integration(), provider.credential());
            let list = core.models(&name, &credential, Freshness::AskAgain).await;
            list.map_err(|problem| match problem {
                ModelError::SignInNeeded => provider.how_to_sign_in().into(),
                other => other.to_string(),
            })
        })
    }

    /// Saves the API key of a provider.
    pub fn save_key(
        &self,
        provider: &'static Provider,
        key: Secret,
    ) -> impl Future<Output = Result<(), String>> {
        let keys = self.keys.clone();
        self.does(async move { keys.save(provider.credential(), key).await })
    }

    /// Hands work over to the threads of the core.
    fn does<T: Send + 'static>(
        &self,
        work: impl Future<Output = Result<T, String>> + Send + 'static,
    ) -> impl Future<Output = Result<T, String>> {
        let done = self.threads.spawn(work);
        async { done.await.map_err(|problem| problem.to_string())? }
    }
}
