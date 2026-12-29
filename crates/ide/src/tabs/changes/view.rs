//! Draws the changed lines.

use gpui_kit::{
    component::{
        alert::Alert,
        button::Button,
        diff::{Diff, DiffMode},
        h_flex, v_flex, ActiveTheme as _, Sizable as _,
    },
    *,
};
use rusty_app::changes::OpenChanges;

use super::{how_many, ChangesTab};

impl ChangesTab {
    fn draw_top(&self, open: &OpenChanges, cx: &mut Context<Self>) -> impl IntoElement {
        let other = match self.lines.read(cx).mode() {
            DiffMode::Split => "One column",
            _ => "Side by side",
        };
        let turn = Button::new("turn")
            .small()
            .label(other)
            .on_click(cx.listener(|tab, _, window, cx| tab.turn(window, cx)));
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
        let problems = self.problems.iter().enumerate();
        let problems = problems.map(|(place, why)| Alert::error(("not-shown", place), why.clone()));
        tab.child(self.draw_top(&open, cx))
            .children(more)
            .children(problems)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .child(Diff::new(&self.lines).size_full()),
            )
    }
}
