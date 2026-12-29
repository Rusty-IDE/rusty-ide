//! What the agent changed in a chat, line by line.
//!
//! `decide.rs` has the buttons to keep or undo it. The chat uses them, too. `choose.rs` asks which files, `tab.rs` says what this
//! is as a tab, and `view.rs` draws it.
//!
//! # State it owns
//! How the lines are shown. What is open comes from the shared state.

mod choose;
mod decide;
mod tab;
mod view;

use std::sync::Arc;

use gpui_kit::*;
use rusty_app::{changes::OpenChanges, chats::ChatId, projects::Project};

use crate::{lines::Lines, shared::Shared};

pub use self::decide::{how_many, Decide};

/// See the module.
pub struct ChangesTab {
    decide: Entity<Decide>,
    open: Option<Arc<OpenChanges>>,
    lines: Lines,
    _follows: Subscription,
}

impl ChangesTab {
    pub fn new(chat: ChatId, project: &Project, shared: Shared, cx: &mut Context<Self>) -> Self {
        let follows = cx.observe(&shared.state, |tab, _, cx| tab.follow(cx));
        let mut tab = Self {
            decide: cx.new(|cx| Decide::new(chat, project, shared, cx)),
            open: None,
            lines: Lines::new(cx),
            _follows: follows,
        };
        tab.follow(cx);
        tab
    }

    /// Shows what is open now.
    fn follow(&mut self, cx: &mut Context<Self>) {
        let open = self.decide.read(cx).open(cx);
        if open == self.open {
            return;
        }
        let files = open.iter().flat_map(|open| &open.files);
        let files = files.map(|file| (file.path.as_str(), file.patch.as_str()));
        self.lines.show(files, cx);
        self.open = open;
        cx.notify();
    }

    /// Changes between one column and two.
    fn turn(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.lines.turn(cx);
        cx.notify();
    }
}
