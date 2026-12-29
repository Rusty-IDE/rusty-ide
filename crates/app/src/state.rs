//! What is selected now, for the whole app.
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

use std::path::PathBuf;

use tokio::sync::watch;

/// See the module.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AppState {
    /// The Git repository the user works with. It is one of the open project.
    pub repository: Option<PathBuf>,
}

/// Holds the [`AppState`], and tells everyone who follows it. Cheap to share.
#[derive(Clone, Default)]
pub struct SharedState(watch::Sender<AppState>);

impl SharedState {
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
