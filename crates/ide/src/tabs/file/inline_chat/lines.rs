//! Where in the text a chat is.

use std::{cell::Cell, ops::Range, path::PathBuf, rc::Rc};

use gpui_kit::{
    component::{
        input::{
            EditorState, OverviewRulerDecoration, OverviewRulerDecorationCollection, RopeExt as _,
            Spacer, SpacerProvider,
        },
        ActiveTheme as _,
    },
    *,
};
use rusty_app::chats::Spot;

/// The lines the chat is about. They move with the text.
#[derive(Clone)]
pub struct Lines {
    text: WeakEntity<EditorState>,
    pub mark: OverviewRulerDecorationCollection,
}

impl Lines {
    /// Those with something selected, or the one with the cursor.
    pub fn selected(text: &Entity<EditorState>, cx: &mut App) -> Self {
        let mark = text.update(cx, |text, cx| {
            text.create_overview_ruler_decorations_collection(vec![], cx)
        });
        let lines = Self {
            text: text.downgrade(),
            mark,
        };
        lines.go_to_selection(cx);
        lines
    }

    pub fn go_to_selection(&self, cx: &mut App) {
        let Some(text) = self.text.upgrade() else {
            return;
        };
        let range = whole_lines(text.read(cx));
        let color = cx.theme().primary;
        let mark = OverviewRulerDecoration::new(range).with_color(color);
        self.mark.set(vec![mark], cx);
    }

    pub fn range(&self, cx: &App) -> Range<usize> {
        self.mark.get_ranges(cx).pop().unwrap_or_default()
    }

    /// The last one, counted from 0. The chat is below it.
    pub fn last(&self, cx: &App) -> Option<usize> {
        let text = self.text.upgrade()?;
        let end = self.range(cx).end;
        Some(text.read(cx).text().offset_to_point(end).row)
    }

    pub fn spot(&self, file: PathBuf, cx: &App) -> Spot {
        let range = self.range(cx);
        let Some(text) = self.text.upgrade() else {
            return Spot {
                file,
                lines: 1..=1,
                text: String::new(),
            };
        };
        let text = text.read(cx).text();
        let line = |offset| text.offset_to_point(offset).row + 1;
        Spot {
            file,
            lines: line(range.start)..=line(range.end),
            text: text.slice(range).to_string(),
        }
    }
}

/// From the start of the first selected line to the end of the last one.
fn whole_lines(text: &EditorState) -> Range<usize> {
    let (selected, text) = (text.selected_range(), text.text());
    let first = text.offset_to_point(selected.start).row;
    let last = text.offset_to_point(selected.end);
    // A line of which nothing is selected does not count.
    let is_after = last.column == 0 && last.row > first;
    let last = last.row - usize::from(is_after);
    text.line_start_offset(first)..text.line_end_offset(last)
}

/// The blank rows for the chat.
pub struct Blank {
    pub lines: Lines,
    pub rows: Rc<Cell<usize>>,
}

impl SpacerProvider for Blank {
    fn spacers(&self, _: Range<usize>, cx: &App) -> Vec<Spacer> {
        let line = self.lines.last(cx).into_iter();
        line.map(|line| Spacer::below(line, self.rows.get()))
            .collect()
    }
}
