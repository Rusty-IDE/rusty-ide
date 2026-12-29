//! Draws the changed lines.

use gpui_kit::{
    component::{alert::Alert, h_flex, v_flex, ActiveTheme as _},
    *,
};
use rusty_app::changes::OpenChanges;

use super::{how_many, ChangesTab};

impl ChangesTab {
    fn draw_top(&self, open: &OpenChanges, cx: &mut Context<Self>) -> impl IntoElement {
        let turn = self.lines.turn_button(cx);
        let turn = turn.on_click(cx.listener(|tab, _, window, cx| tab.turn(window, cx)));
        h_flex()
            .min_h(rems(2.75))
            .flex_none()
            .px_4()
            .py_1()
            .gap_2()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(div().flex_1().text_sm().child(how_many(open)))
            .child(turn)
            .child(self.decide.clone())
    }
}

impl Render for ChangesTab {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tab = v_flex().size_full().bg(cx.theme().background);
        let Some(open) = self.open.clone() else {
            let nothing = "Nothing to keep or undo. Changes are shown here when the agent is done.";
            return tab
                .items_center()
                .justify_center()
                .text_color(cx.theme().muted_foreground)
                .child(nothing);
        };
        let more = open.may_be_more.then(|| {
            let hint = "Commands may have changed more files than these.";
            Alert::warning("more", hint)
        });
        tab.child(self.draw_top(&open, cx))
            .children(more)
            .child(self.lines.draw())
    }
}
