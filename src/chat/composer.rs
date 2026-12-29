//! Draws the field in which the user writes, with the model and the buttons.

use gpui_kit::{
    component::{
        button::{Button, ButtonVariants as _},
        h_flex,
        input::Textarea,
        shimmer::ShimmerText,
        v_flex, ActiveTheme as _, Disableable as _, IconName, Sizable as _,
    },
    prelude::FluentBuilder as _,
    *,
};

use super::{Chat, ChatEvent};

impl Chat {
    pub(super) fn draw_composer(&self, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .w_full()
            .p_2()
            .gap_2()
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
        let model = self.settings.read(cx).model.as_ref();
        let model = model.map_or("Pick a model".into(), |model| model.label.clone());
        let is_empty = self.text.read(cx).value().trim().is_empty();
        h_flex()
            .gap_2()
            .child(
                Button::new("model")
                    .ghost()
                    .small()
                    .label(model)
                    .dropdown_caret(true)
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(ChatEvent::PickModel))),
            )
            .child(div().flex_1())
            .when(self.is_working, |buttons| {
                let stop = cx.listener(|chat, _, _, _| chat.project.stop(chat.id));
                buttons
                    .child(ShimmerText::new("Working…").text_sm())
                    .child(Button::new("stop").small().label("Stop").on_click(stop))
            })
            .child(
                Button::new("send")
                    .primary()
                    .small()
                    .icon(IconName::ArrowUp)
                    .tooltip("Send")
                    .disabled(is_empty)
                    .on_click(cx.listener(|chat, _, window, cx| chat.send(window, cx))),
            )
    }
}
