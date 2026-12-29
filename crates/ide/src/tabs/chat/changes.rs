//! Draws the bar with what the agent changed.

use gpui_kit::{
    component::{
        button::{Button, ButtonVariants as _},
        h_flex, ActiveTheme as _, Sizable as _,
    },
    *,
};

use crate::tabs::changes::how_many;

use super::{Chat, ShowChanges};

impl Chat {
    /// Only while there is something to keep or undo.
    pub(super) fn draw_changes(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let open = self.decide.read(cx).open(cx)?;
        let show = Button::new("show-changes")
            .primary()
            .small()
            .label("Show")
            .on_click(cx.listener(|_, _, _, cx| cx.emit(ShowChanges)));
        let bar = h_flex()
            .w_full()
            .px_3()
            .py_2()
            .gap_2()
            .bg(cx.theme().sidebar)
            .border_1()
            .border_color(cx.theme().border)
            .rounded(cx.theme().radius_lg)
            .child(div().flex_1().text_sm().child(how_many(&open)))
            .child(show)
            .child(self.decide.clone());
        Some(bar)
    }
}
