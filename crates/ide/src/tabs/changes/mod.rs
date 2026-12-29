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

use gpui_kit::{
    component::diff::{DiffFile, DiffMode, DiffState},
    *,
};
use rusty_app::{changes::OpenChanges, chats::ChatId, projects::Project};

use crate::shared::Shared;

pub use self::decide::{how_many, Decide};

/// See the module.
pub struct ChangesTab {
    decide: Entity<Decide>,
    open: Option<Arc<OpenChanges>>,
    lines: Entity<DiffState>,
    /// Files that cannot be shown, and why.
    problems: Vec<String>,
    _follows: Subscription,
}

impl ChangesTab {
    pub fn new(chat: ChatId, project: &Project, shared: Shared, cx: &mut Context<Self>) -> Self {
        let follows = cx.observe(&shared.state, |tab, _, cx| tab.follow(cx));
        let mut tab = Self {
            decide: cx.new(|cx| Decide::new(chat, project, shared, cx)),
            open: None,
            lines: cx.new(|cx| DiffState::new([], cx)),
            problems: Vec::new(),
            _follows: follows,
        };
        tab.follow(cx);
        tab
    }

    /// Shows what is open now. The same again would scroll to the beginning.
    fn follow(&mut self, cx: &mut Context<Self>) {
        let open = self.decide.read(cx).open(cx);
        if open == self.open {
            return;
        }
        self.problems.clear();
        let mut files = Vec::new();
        for file in open.iter().flat_map(|open| &open.files) {
            match DiffFile::parse(&file.patch) {
                Ok(parsed) => files.extend(parsed),
                Err(why) => {
                    let problem = format!("{} cannot be shown: {why}", file.path);
                    self.problems.push(problem);
                }
            }
        }
        self.lines
            .update(cx, |lines, cx| lines.set_files(files, cx));
        self.open = open;
        cx.notify();
    }

    /// Changes between one column and two.
    fn turn(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.lines.update(cx, |lines, cx| {
            let other = match lines.mode() {
                DiffMode::Split => DiffMode::Unified,
                _ => DiffMode::Split,
            };
            lines.set_mode(other, cx);
        });
        cx.notify();
    }
}
