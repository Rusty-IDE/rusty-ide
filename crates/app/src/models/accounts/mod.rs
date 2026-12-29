//! How the providers know the user.
//!
//! [`Account`] is the same for all of them, and [`Way`] is what differs: an API key, or a page in the browser.
//! Each behaviour has a file: `key.rs`, `copilot.rs`, `codex.rs`, and `nobody.rs` for a server that asks nobody. A new one is written beside them, and picked in
//! `providers.rs`.
//!
//! [`Accounts`] in `known.rs` is what the window uses. It keeps what is known in the [shared state](crate::state), and signs in
//! as a [process](crate::processes).

mod codex;
mod codex_login;
mod codex_sign_in;
mod copilot;
mod key;
mod known;
mod nobody;
mod sign_in;

use async_trait::async_trait;

use crate::{processes::SignsOfLife, programs::Program};

pub use self::known::Accounts;
pub(crate) use self::{
    codex::{CodexAccount, CodexProgram},
    codex_sign_in::CodexSignIn,
    copilot::CopilotAccount,
    key::KeyAccount,
    nobody::NoAccount,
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
}

/// How the user signs in, with what does it.
pub enum Way<'a> {
    /// With an API key that the user enters.
    Key(&'a dyn TakesKey),
    /// On a page of the provider.
    Browser(&'a dyn InBrowser),
    /// Not at all: everyone may use it.
    Open,
}

impl Way<'_> {
    /// What to do first, for the user.
    pub fn hint(&self) -> &'static str {
        match self {
            Self::Key(_) => "Enter an API key to see the models.",
            Self::Browser(_) => "Sign in to see the models.",
            Self::Open => "It wants no sign-in.",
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
    /// The program that has to be downloaded before, if any. The user is asked first.
    fn needs(&self) -> Option<&'static Program> {
        None
    }

    /// Downloads what it needs. Only after the user agreed.
    async fn download(&self, _: &SignsOfLife) -> Result<(), String> {
        Ok(())
    }

    /// Signs in, and tells who it is. `show` is called with what the user has to do. Dropping it cancels it.
    async fn sign_in(&self, show: &(dyn Fn(Step) + Send + Sync)) -> Result<Who, String>;
}

/// What the user has to do in the browser.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    /// The page to sign in on.
    pub page: String,
    /// The code to enter there. Without one, the page is open already.
    pub code: Option<String>,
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
