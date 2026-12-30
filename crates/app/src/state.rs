//! What is selected and known now, for the whole app.
//!
//! # What it does
//! Any part may change it, and any part may follow it. So the Git panel can pick a repository that the title bar shows, without
//! the two knowing each other.
//!
//! # State it owns
//! [`AppState`]. It is not saved: the next start begins without it. What should last is a [setting](crate::settings), or in the
//! [memory](crate::memory).
//!
//! # What belongs here
//! Only what several parts need. What one tab or panel needs alone stays in it.

use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
    sync::Arc,
};

use tokio::sync::watch;

use crate::{
    changes::OpenChanges,
    chats::ChatId,
    library::Listed,
    models::{Offer, Step, Told, Who},
    updates::Update,
};

/// See the module.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AppState {
    /// The Git repository the user works with. It is one of the open project.
    pub repository: Option<PathBuf>,
    /// Who is signed in, by the name of the provider. One that nobody has asked about yet is missing.
    pub accounts: BTreeMap<String, Who>,
    /// The models of the providers the user has an account with, by the name of the provider.
    pub offers: BTreeMap<String, Offer>,
    /// How much of the subscriptions is used, by the name of the provider.
    pub usages: BTreeMap<String, Told>,
    /// The provider the user wants to see. Whoever shows the providers goes there, and takes it out.
    pub show_provider: Option<String>,
    /// What the user has to do in the browser, for each sign-in that waits for it.
    pub sign_ins: BTreeMap<String, Step>,
    /// What the user can keep or undo, by chat.
    pub changes: BTreeMap<ChatId, Arc<OpenChanges>>,
    /// The chats in which the agent works.
    pub working: BTreeSet<ChatId>,
    /// The skills of the open project, and its workflows.
    pub skills: Arc<Listed>,
    pub workflows: Arc<Listed>,
    /// Where the user wants to go in a file. Whoever shows the file goes there, and takes it out.
    pub go_to: Option<PlaceInFile>,
    /// The chats that are open in a file, and in which.
    pub inline_chats: BTreeMap<ChatId, PathBuf>,
    /// The one of these the user wants to see. The file goes to it, and takes it out.
    pub show_inline_chat: Option<ChatId>,
    /// The chat whose last run the user wants to see. Whoever shows the runs goes there, and takes it out.
    pub show_run: Option<ChatId>,
    /// Whether the user looks at Rusty, and not at another app.
    pub is_in_front: bool,
    /// The chat of a notification that the user clicked. The window goes there, and takes it out.
    pub show_chat: Option<ChatId>,
    /// A newer version of Rusty, if there is one.
    pub update: Option<Update>,
    /// The new version was downloaded for the user. The window starts Rusty again, and takes it out.
    pub restart_to_update: bool,
    /// The chats whose work was undone. Whoever shows one reads it again, and takes it out.
    pub undone: BTreeSet<ChatId>,
}

/// A line of a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaceInFile {
    pub path: PathBuf,
    /// Counted from 1.
    pub line: u32,
}

/// Holds the [`AppState`], and tells everyone who follows it. Cheap to share.
#[derive(Clone, Default)]
pub struct SharedState(watch::Sender<AppState>);

impl SharedState {
    /// How it is now.
    pub fn now(&self) -> AppState {
        self.0.borrow().clone()
    }

    /// Tells about every change.
    pub fn changes(&self) -> watch::Receiver<AppState> {
        self.0.subscribe()
    }

    /// Changes something. Nobody is told when it is the same as before.
    pub fn change(&self, edit: impl FnOnce(&mut AppState)) {
        self.0.send_if_modified(|state| {
            let before = state.clone();
            edit(state);
            *state != before
        });
    }
}
