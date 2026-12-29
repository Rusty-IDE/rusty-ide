//! What the agent changed in a chat, and what the user does with it.
//!
//! # What it does
//! [`Changes`] keeps or undoes the open changes of a chat. `with_core.rs` is the bridge to the core, and `patch.rs` writes down
//! what is different in a file.
//!
//! # State it owns
//! None. The core keeps the files as they were, also after a crash. What is open is in the [shared state](crate::state), so
//! every part of the window shows the same.
//!
//! # Known weaknesses
//! - The user chooses whole files, not lines.
//! - Finished work can be undone until the next message of the chat. After that, only Git helps.

mod patch;
mod with_core;

use async_trait::async_trait;

use crate::chats::ChatId;

pub(crate) use self::with_core::CoreChanges;

/// Decides about the changes of a chat. What is open afterwards is in the [shared state](crate::state). All errors are for the
/// user, and nothing was changed then.
#[async_trait]
pub trait Changes: Send + Sync {
    /// Finds out what is open.
    async fn look(&self, chat: ChatId);

    /// Keeps all changes. They cannot be undone any more.
    async fn keep(&self, chat: ChatId) -> Result<(), String>;

    /// Puts every file back as it was before, except these. The user was asked, also about files that someone else changed.
    async fn undo(&self, chat: ChatId, except: Vec<String>) -> Result<(), String>;
}

/// What the user can still keep or undo.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OpenChanges {
    /// By path.
    pub files: Vec<ChangedFile>,
    /// Commands may have changed more than this.
    pub may_be_more: bool,
}

/// A file that is not as it was before the agent worked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangedFile {
    /// Its path in the project.
    pub path: String,
    /// What is different, as Git would write it.
    pub patch: String,
    /// Someone else changed it after the agent, such as the user. Undoing loses that, too.
    pub changed_by_others: bool,
}
