//! Draws a terminal, and what is around it.

use gpui_kit::{
    component::{alert::Alert, v_flex, ActiveTheme as _},
    TestSupportExt as _, *,
};

use super::{draw::letters, keys::CONTEXT, TerminalTab};

impl Render for TerminalTab {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The keys are only for the letters. The field for searching has its own.
        let shell = div()
            .id("terminal")
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .size_full()
            .cursor_text();
        let shell = Self::with_mouse(Self::with_keys(shell, cx), cx).test_support();
        let problem = self.problem.clone();
        let ended = self.news.ended.map(|_| "The shell ended.".into());
        let notice = problem.or(ended).map(|says| Alert::info("ended", says));
        v_flex()
            .size_full()
            .bg(cx.theme().background)
            .children(self.draw_find(cx))
            .children(notice)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .pl_2()
                    .pt_1()
                    .child(shell.child(letters(&cx.entity()))),
            )
    }
}
