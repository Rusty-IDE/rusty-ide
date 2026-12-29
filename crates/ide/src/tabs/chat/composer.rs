//! Draws the bar above a chat, and the field in which the user writes.

use gpui_kit::{
    component::{
        button::{Button, ButtonVariants as _},
        h_flex,
        input::Textarea,
        shimmer::ShimmerText,
        v_flex, ActiveTheme as _, Disableable as _, IconName, Sizable as _,
    },
    *,
};

use crate::tabs::{integrations::picker, State, Tab as _};

use super::Chat;

impl Chat {
    /// The model, what the user can pick for the next message, and what the agent is doing.
    pub(super) fn draw_top(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let model = self.shared.settings.read(cx).model.as_ref();
        let model = model.map_or("Pick a model".into(), |model| model.label.clone());
        let pick = cx.listener(|chat, _, window, cx| picker::open(&chat.shared, window, cx));
        let state = match self.state(cx) {
            State::Asks => div()
                .text_color(cx.theme().warning)
                .child("Waits for your answer")
                .into_any_element(),
            State::Working => ShimmerText::new("Working…").into_any_element(),
            State::Quiet => "Ready".into_any_element(),
        };
        h_flex()
            .h(rems(2.25))
            .flex_none()
            .px_4()
            .justify_between()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        Button::new("model")
                            .outline()
                            .small()
                            .label(model)
                            .dropdown_caret(true)
                            .on_click(pick),
                    )
                    .child(self.draw_modes(cx))
                    .child(self.draw_skills(cx))
                    .child(self.draw_workflows(cx)),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(state),
            )
    }

    pub(super) fn draw_composer(&self, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .w_full()
            .p_2()
            .gap_2()
            .bg(cx.theme().sidebar)
            .border_1()
            .border_color(cx.theme().border)
            .rounded(cx.theme().radius_lg)
            .child(
                Textarea::new(&self.text)
                    .appearance(false)
                    .aria_label("Message"),
            )
            .child(self.draw_buttons(cx))
    }

    fn draw_buttons(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let is_empty = self.text.read(cx).value().trim().is_empty();
        let hint = div()
            .flex_1()
            .px_2()
            .text_xs()
            .text_color(cx.theme().muted_foreground)
            .child("Enter to send, Shift+Enter for a new line");
        let stop = self.conversation.is_working().then(|| {
            let stop = cx.listener(|chat, _, _, _| chat.conversation.stop());
            Button::new("stop").small().label("Stop").on_click(stop)
        });
        h_flex().gap_2().child(hint).children(stop).child(
            Button::new("send")
                .primary()
                .small()
                .icon(IconName::ArrowUp)
                .label("Send")
                .disabled(is_empty)
                .on_click(cx.listener(|chat, _, window, cx| chat.send(window, cx))),
        )
    }
}
