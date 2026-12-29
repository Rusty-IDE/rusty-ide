//! Draws the difference.

use gpui_kit::{
    component::{button::Button, h_flex, v_flex, ActiveTheme as _, Sizable as _},
    *,
};

use crate::{sidebar::OpenTab, tabs::What};

use super::Difference;

impl Difference {
    fn draw_top(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let path = self.file.repository.join(&self.file.path);
        let edit = path.is_file().then(|| {
            Button::new("edit")
                .small()
                .label("Edit")
                .on_click(cx.listener(move |_, _, _, cx| {
                    cx.emit(OpenTab(What::File(path.clone())));
                }))
        });
        let turn = self.lines.turn_button(cx);
        let turn = turn.on_click(cx.listener(|tab, _, window, cx| tab.turn(window, cx)));
        h_flex()
            .min_h(rems(2.75))
            .flex_none()
            .px_4()
            .gap_2()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_sm()
                    .child(self.file.path.clone()),
            )
            .child(turn)
            .children(edit)
    }
}

impl Render for Difference {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tab = v_flex().size_full().bg(cx.theme().background);
        let tab = tab.child(self.draw_top(cx));
        let hint = match &self.patch {
            None => "Reading…",
            Some(Err(why)) => why,
            Some(Ok(patch)) if patch.is_empty() => {
                "There is nothing different here any more. It may be in another list now."
            }
            Some(Ok(_)) => return tab.child(self.lines.draw()),
        };
        let hint = div()
            .p_4()
            .text_sm()
            .text_color(cx.theme().muted_foreground)
            .child(hint.to_owned());
        tab.child(hint)
    }
}
