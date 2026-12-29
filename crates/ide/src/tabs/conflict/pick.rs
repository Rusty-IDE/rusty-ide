//! What the user wants instead of a conflict: one of the sides or both, and then perhaps edited.

use gpui_kit::{component::input::TextareaState, *};
use rusty_app::git::joined;

use super::ConflictTab;

/// Where the text comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Yours,
    Theirs,
    /// First yours.
    Both,
}

/// See the module.
pub struct Pick {
    picked: String,
    pub editor: Entity<TextareaState>,
}

impl Pick {
    pub fn new(
        source: Source,
        (yours, theirs): (&str, &str),
        window: &mut Window,
        cx: &mut Context<ConflictTab>,
    ) -> Self {
        let picked = match source {
            Source::Yours => yours.into(),
            Source::Theirs => theirs.into(),
            Source::Both => joined([yours, theirs]),
        };
        let shown = shown(&picked).to_owned();
        let editor = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(1, 30)
                .placeholder("Nothing. Type here, or leave it out.")
                .default_value(shown)
        });
        Self { picked, editor }
    }

    /// The lines for the file.
    pub fn text(&self, cx: &App) -> String {
        let typed = self.editor.read(cx).value();
        if *typed == *shown(&self.picked) {
            // This also tells one empty line from none.
            return self.picked.clone();
        }
        let is_whole = typed.is_empty() || typed.ends_with('\n');
        let end = if is_whole { "" } else { "\n" };
        format!("{typed}{end}")
    }
}

/// Without the last line end, which would look like one more line.
pub fn shown(text: &str) -> &str {
    text.strip_suffix('\n').unwrap_or(text)
}
