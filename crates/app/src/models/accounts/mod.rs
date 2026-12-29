//! How the providers know the user.
//!
//! [`Account`] is the same for all of them, and [`Way`] is what differs: an API key, a page in the browser, or another program.
//! Each behaviour has a file: `key.rs`, `copilot.rs` and `codex.rs`. A new one is written beside them, and picked in
//! `providers.rs`.
//!
//! [`Accounts`] in `known.rs` is what the window uses. It keeps what is known in the [shared state](crate::state), and signs in
//! as a [process](crate::processes).

mod codex;
mod codex_sign_in;
mod copilot;
mod key;
mod known;
mod sign_in;

use async_trait::async_trait;

pub use self::known::Accounts;
pub(crate) use self::{
    codex::CodexAccount, codex_sign_in::CodexSignIn, copilot::CopilotAccount, key::KeyAccount,
};

/// The user's account with one provider.
///
/// Every implementation must ask the provider nothing, except to sign in.
#[async_trait]
pub trait Account: Send + Sync {
    /// How the user signs in.
    fn way(&self) -> Way<'_>;

    /// Who is signed in, as far as this computer knows. The provider may see it differently.
    async fn who(&self) -> Result<Who, String>;

    /// Forgets the key or the sign-in on this computer.
    async fn sign_out(&self) -> Result<(), String>;

    /// What else stops working after signing out, in a sentence. The user is asked first.
    fn sign_out_also(&self) -> Option<&'static str> {
        None
    }
}

/// How the user signs in, with what does it.
pub enum Way<'a> {
    /// With an API key that the user enters.
    Key(&'a dyn TakesKey),
    /// On a page of the provider.
    Browser(&'a dyn InBrowser),
    /// With another program, by this command.
    Program(&'static str),
}

impl Way<'_> {
    /// What to do first, for the user.
    pub fn hint(&self) -> String {
        match self {
            Self::Key(_) => "Enter an API key to see the models.".into(),
            Self::Browser(_) => "Sign in to see the models.".into(),
            Self::Program(command) => {
                format!("Sign in with its own program first: run `{command}` in a terminal.")
            }
        }
    }
}

/// Knows the user by an API key.
#[async_trait]
pub trait TakesKey: Send + Sync {
    /// Where the key is kept, for the user.
    fn place(&self) -> &'static str;

    /// Saves a key, in place of the old one.
    async fn save(&self, key: String) -> Result<(), String>;
}

/// Knows the user after a sign-in on a page of the provider.
#[async_trait]
pub trait InBrowser: Send + Sync {
    /// Signs in, and gives the name of the account. `show` is called with what the user has to do. Dropping it cancels it.
    async fn sign_in(&self, show: &(dyn Fn(Step) + Send + Sync)) -> Result<String, String>;
}

/// What the user has to do in the browser.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    /// The page to open.
    pub page: String,
    /// The code to enter there.
    pub code: String,
}

/// Who is signed in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Who {
    Nobody,
    /// Somebody, whose name is not known.
    Somebody,
    /// The name of the account.
    Named(String),
}
