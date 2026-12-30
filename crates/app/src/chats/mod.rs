//! The conversations with the agent.
//!
//! # What it does
//! [`Chats`] lists them and lets the agent work. [`Conversation`] is one that the user looks at: what was said, what the agent
//! asks, what it works on (`work.rs`), how it is held (`pace.rs`), how full it is (`fill.rs`), what happens at the limit of a
//! provider (`limit.rs`), and what the user wants for the next message (`wish.rs`, or a `command.rs` in its text).
//! `with_core.rs` is the bridge to the core and nothing else, `recipe.rs` says to it what the user wants, `spot.rs` where in a file, `connected.rs` adds the servers of the user, `user.rs` asks the user on behalf
//! of the core, `auto_mode.rs` answers for a user who wants that, `ask.rs` puts what is asked into words, `worth_telling.rs` is what the user
//! hears about in a notification, and `transcript` turns what happened into a list to show.
//!
//! # State it owns
//! None. The core saves the chats, in `.rusty/chats/chats.db` of the project.
//!
//! # Why it is built this way
//! Everything a chat can show or do is here, so it can be tested without a window. The window only draws a [`Conversation`].
//!
//! # Known weaknesses
//! - When a [`Conversation`] is dropped, its run stops, because nobody could answer it. The window therefore keeps every chat
//!   it opened.

mod ask;
mod auto_mode;
mod command;
mod connected;
mod conversation;
mod fill;
mod limit;
mod pace;
mod recipe;
mod spot;
mod transcript;
mod user;
mod wish;
mod with_core;
mod work;
mod worth_telling;

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use tokio::sync::mpsc::Sender;
use uuid::Uuid;

use crate::{intelligence::Crew, models::PickedModel};

pub use self::{
    ask::{Ask, Choice},
    command::{commands_for, Command},
    conversation::Conversation,
    fill::Fill,
    limit::{waiting, Limit, Stage, Wait},
    pace::Pace,
    spot::Spot,
    transcript::{said_with, Change, Item, ToolState, ToolUse, Transcript},
    wish::{GoalWish, Mode, Wish, WorkflowWish},
    work::{Line, LineState, ShownGoal, ShownWorkflow, Work},
};
pub(crate) use self::{
    connected::ConnectedCore,
    transcript::{about, wrong},
    user::{Request, User},
    with_core::{CoreChats, News},
};

/// Which chat it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct ChatId(pub Uuid);

impl ChatId {
    /// For a new chat.
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

impl Default for ChatId {
    fn default() -> Self {
        Self::new()
    }
}

/// The chats of a project.
#[async_trait]
pub trait Chats: Send + Sync {
    /// The saved ones, the one used last first.
    async fn list(&self) -> Result<Vec<SavedChat>, String>;

    /// Opens one of them.
    async fn load(&self, chat: ChatId) -> Result<Loaded, String>;

    /// Gives a message to the run that works in the chat, or starts one. What happens then is told in `heard`.
    fn say(&self, message: Message, heard: Sender<Heard>);

    /// Steers the run that works in a chat. What comes of it is heard a little later.
    fn steer(&self, chat: ChatId, how: Steer);
}

/// What the user can do with a run that works.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Steer {
    Stop,
    /// Ends the current step, and holds then.
    Pause,
    /// Goes on after a pause.
    GoOn,
}

/// A chat in the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedChat {
    pub id: ChatId,
    /// The beginning of the first message, in one line.
    pub title: String,
    /// When it was used last: the time when that was today, and otherwise the day.
    pub used: String,
    /// How many messages the user sent.
    pub messages: u64,
}

/// A chat as it was saved.
#[derive(Debug, Default)]
pub struct Loaded {
    /// What was said.
    pub transcript: Transcript,
    pub work: Work,
    /// The mode it was used in last.
    pub mode: Mode,
    /// The model that answered last. `None` when the older app saved it.
    pub model: Option<PickedModel>,
    /// How full it was when the model was asked last.
    pub fill: Option<Fill>,
}

/// What the user wrote, and who answers it.
pub struct Message {
    /// The chat it belongs to. An unknown one begins a new chat.
    pub chat: ChatId,
    pub text: String,
    /// The models that work on it.
    pub crew: Crew,
    /// What the user wants besides. A message that joins a run cannot change any of it.
    pub wish: Wish,
    /// Where in a file the user wrote it, in an inline chat.
    pub spot: Option<Spot>,
}

/// Something that a chat hears about its run. [`Conversation::hear`] understands it.
pub struct Heard(pub(crate) News);
