//! A file, to read and to edit it.
//!
//! What the user types is saved by itself. That is done by the [document](Editing) behind the tab, which also notices when someone
//! else changes the file. Two tabs with the same file share it. `inline_chat.rs` puts a chat between the lines.

mod inline_chat;
mod tab;
mod view;

use std::{mem::replace, path::PathBuf, sync::Arc};

use gpui_kit::{
    component::input::{EditorState, InputEvent, Position},
    *,
};
use rusty_app::{
    files::{edits, moved, Editing, Shown},
    projects::Project,
};

use crate::shared::{follow, Shared};

pub use self::inline_chat::ChatOpened;
use self::inline_chat::InlineChat;

/// What is lost when a file that is not saved is closed.
pub const LOST: &str = "Some changes in a file are not saved. They will be lost.";

/// See the module.
pub struct FileTab {
    path: PathBuf,
    shared: Shared,
    editing: Editing,
    /// How the file is.
    shown: Entity<Shown>,
    text: Entity<EditorState>,
    /// The editor has the text of the file. Before that nothing can be undone.
    has_text: bool,
    project: Option<Arc<Project>>,
    inline: Option<InlineChat>,
    _subscriptions: [Subscription; 3],
}

impl FileTab {
    pub fn new(
        path: PathBuf,
        project: Option<Arc<Project>>,
        shared: Shared,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let extension = path.extension().unwrap_or(path.as_os_str());
        let language = extension.to_string_lossy().into_owned();
        let text = cx.new(|cx| {
            EditorState::new(window, cx)
                .language(language)
                .line_number(true)
                .folding(true)
        });
        let editing = shared.app.documents.open(path.clone());
        let shown = follow(editing.shown(), cx);
        let subscriptions = [
            cx.observe_in(&shared.state, window, |tab, _, window, cx| {
                tab.go_to_place(window, cx);
                tab.go_to_chat(window, cx);
            }),
            cx.observe_in(&shown, window, |tab, _, window, cx| {
                tab.take_news(window, cx);
                cx.notify();
            }),
            cx.subscribe(&text, |tab, text, event, cx| match event {
                InputEvent::Change => tab.editing.edit(&text.read(cx).value()),
                InputEvent::Blur => tab.editing.save(),
                InputEvent::Focus | InputEvent::PressEnter { .. } => {}
            }),
        ];
        let mut tab = Self {
            path,
            shared,
            editing,
            shown,
            text,
            has_text: false,
            project,
            inline: None,
            _subscriptions: subscriptions,
        };
        // Another tab may have the file open already.
        tab.take_news(window, cx);
        tab
    }

    /// Shows what was changed elsewhere.
    fn take_news(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(news) = self.editing.news() else {
            return;
        };
        let has_text = replace(&mut self.has_text, true);
        self.text.update(cx, |text, cx| {
            if has_text {
                let before = text.value();
                let (edits, selected) = (edits(&before, &news), text.selected_range());
                let scrolled = text.scroll_offset();
                text.replace_ranges(edits.clone(), window, cx);
                // The user goes on in the same place.
                let selected = moved(selected.start, &edits)..moved(selected.end, &edits);
                text.set_selected_range(selected, cx);
                text.set_scroll_offset(scrolled, cx);
            } else {
                text.set_value(news.to_string(), window, cx);
            }
        });
        self.go_to_place(window, cx);
    }

    /// Goes to the line that the user picked elsewhere, as soon as there is text.
    fn go_to_place(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let state = &self.shared.app.state;
        let wanted = state.now().go_to;
        let Some(place) = wanted.filter(|place| place.path == self.path && self.has_text) else {
            return;
        };
        state.change(|state| state.go_to = None);
        let start = Position::new(place.line.saturating_sub(1), 0);
        self.text.update(cx, |text, cx| {
            text.set_cursor_position(start, window, cx);
            text.focus(window, cx);
        });
    }

    fn copy_path(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        let path = self.path.display().to_string();
        cx.write_to_clipboard(ClipboardItem::new_string(path));
    }
}
