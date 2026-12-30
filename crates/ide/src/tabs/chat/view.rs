//! Draws a chat.

use gpui_kit::{
    component::{alert::Alert, v_flex, ActiveTheme as _},
    *,
};

use super::Chat;

impl Render for Chat {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .size_full()
            .min_w_0()
            .bg(cx.theme().background)
            .on_action(cx.listener(Self::find))
            .child(self.draw_top(cx))
            .children(self.draw_search(cx))
            .child(self.draw_items(cx))
            .child(
                v_flex()
                    .w_full()
                    .max_w(rems(52.))
                    .mx_auto()
                    .px_4()
                    .pb_4()
                    .gap_3()
                    .children(self.problem.clone().map(|why| Alert::error("problem", why)))
                    .children(self.draw_limit(cx))
                    .children(self.draw_goal(cx))
                    .children(self.draw_plan(cx))
                    .children(self.draw_changes(cx))
                    .children(self.draw_request(cx))
                    .children(self.draw_commands(cx))
                    .children(self.draw_files(cx))
                    .child(self.draw_composer(cx)),
            )
    }
}
