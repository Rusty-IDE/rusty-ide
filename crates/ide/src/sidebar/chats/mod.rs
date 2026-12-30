//! The saved chats of the project.

mod panel;
mod view;

use std::sync::Arc;

use gpui_kit::*;
use rusty_app::{
    chats::{ChatId, SavedChat},
    projects::Project,
};

use crate::{shared::Shared, tabs::Sides};

/// See the module.
pub struct ChatList {
    shared: Shared,
    project: Arc<Project>,
    /// Knows which chats are open, and how they are.
    sides: Entity<Sides>,
    /// The one used last first.
    saved: Vec<SavedChat>,
    _follows: Subscription,
}

impl ChatList {
    /// The list is empty until the panel is mounted.
    pub fn new(
        shared: Shared,
        project: Arc<Project>,
        sides: Entity<Sides>,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            shared,
            project,
            _follows: cx.observe(&sides, |_, _, cx| cx.notify()),
            sides,
            saved: Vec::new(),
        }
    }

    /// Whether the chat is saved already.
    pub fn has(&self, chat: ChatId) -> bool {
        self.saved.iter().any(|saved| saved.id == chat)
    }

    /// Reads the list again.
    fn read_list(&self, cx: &mut Context<Self>) {
        let chats = self.project.chats().clone();
        cx.spawn(async move |list, cx| {
            let saved = chats.list().await;
            list.update(cx, |list, cx| match saved {
                Ok(saved) => {
                    list.saved = saved;
                    cx.notify();
                }
                Err(why) => list.shared.tell(why, cx),
            })
        })
        .detach_and_log_err(cx);
    }
}
