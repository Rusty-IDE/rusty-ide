//! What small and special models do beside the one that answers.
//!
//! # What it does
//! Holds what the user wants of them, and makes it ready for the core: `crew.rs` finds everyone who works on a message, and
//! `decisions.rs` gives the agent the tool that decides.
//!
//! - **Auto**: JEV, a model that only makes decisions, says how hard a message is. The model for that level answers it.
//! - **The small model** picks the parts that matter out of long files, web pages and searches, and writes summaries.
//! - **Decisions**: the agent asks JEV when there are several reasonable ways.
//!
//! All of it is optional. Without it, the user picks the model, and the tools look for the words of a request.
//!
//! # State it owns
//! None. What the user wants is in the [settings](crate::settings).

mod crew;
mod decisions;

use rusty_core::protocol::SecretPolicy;
use serde::{Deserialize, Serialize};

use crate::{
    models::{ChosenModel, Who},
    state::AppState,
};

pub use self::crew::Crew;
pub(crate) use self::decisions::Decisions;

/// The provider that has JEV.
pub const JEV_PROVIDER: &str = "openrouter";

/// What the user wants. See the module.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Intelligence {
    /// The name of JEV at its provider.
    pub jev: String,
    /// The models that Auto picks from.
    pub levels: Levels,
    /// The small model. `None` until the user picks one.
    pub small_model: Option<ChosenModel>,
    /// Whether it picks the parts of long files and web pages.
    pub smart_reading: bool,
    /// Whether it says what to search for.
    pub smart_search: bool,
    /// Whether the agent can ask JEV to decide.
    pub decides: bool,
    /// From how many percent on a decision of JEV counts as sure.
    pub sure: u8,
    /// What happens with passwords and keys in what a model reads.
    pub secrets: Secrets,
}

impl Default for Intelligence {
    fn default() -> Self {
        Self {
            jev: "~typesafe/jev-latest".into(),
            levels: Levels::default(),
            small_model: None,
            smart_reading: true,
            smart_search: true,
            decides: false,
            sure: 60,
            secrets: Secrets::default(),
        }
    }
}

impl Intelligence {
    /// Why the user cannot pick Auto yet.
    pub fn why_no_auto(&self, state: &AppState) -> Option<&'static str> {
        let Levels {
            light,
            standard,
            heavy,
        } = &self.levels;
        if !has_jev(state) {
            return Some("Auto needs an API key for OpenRouter, because JEV is asked there.");
        }
        let has_all = light.is_some() && standard.is_some() && heavy.is_some();
        (!has_all).then_some("Pick a model for each level to use Auto.")
    }
}

/// Whether JEV can be asked.
pub fn has_jev(state: &AppState) -> bool {
    let who = state.accounts.get(JEV_PROVIDER);
    who.is_some_and(|who| *who != Who::Nobody)
}

/// Whether a model can only decide, such as JEV itself, and never answer.
pub fn only_decides(model: &str) -> bool {
    let name = model.trim_start_matches('~');
    name.starts_with("typesafe/jev-") && name != "typesafe/jev-router"
}

/// A model for each level of work. All are needed for Auto.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Levels {
    /// Questions, explanations and small edits.
    pub light: Option<ChosenModel>,
    /// A feature or a correction across a few files.
    pub standard: Option<ChosenModel>,
    /// Design, large changes and subtle mistakes.
    pub heavy: Option<ChosenModel>,
}

/// What happens with passwords and keys in what a model reads.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Secrets {
    /// Nobody looks for them.
    Off,
    /// They are sent, and the user is told.
    Warn,
    /// They are hidden from the model.
    #[default]
    Mask,
    /// The message is not sent.
    Block,
}

impl From<Secrets> for SecretPolicy {
    fn from(secrets: Secrets) -> Self {
        match secrets {
            Secrets::Off => Self::Off,
            Secrets::Warn => Self::Warn,
            Secrets::Mask => Self::Mask,
            Secrets::Block => Self::Block,
        }
    }
}
