//! Draws the field in which the user writes, and the buttons below it.

use gpui_kit::{
    component::{
        button::{Button, ButtonVariants as _},
        h_flex,
        input::{Textarea, TextareaState},
        v_flex, ActiveTheme as _, Disableable as _, IconName, Sizable as _,
    },
    *,
};
use rusty_app::chats::Pace;

use super::Chat;

impl Chat {
    pub(super) fn draw_composer(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let composer = v_flex()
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
            .child(self.draw_buttons(cx));
        self.with_keys_for_files(composer, cx)
    }

    fn draw_buttons(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let is_empty = self.text.read(cx).value().trim().is_empty();
        let hint = match self.conversation.pace() {
            Pace::Paused => "The agent reads your messages when it goes on",
            _ => "Enter to send, Shift+Enter for a new line, @ for a file",
        };
        let hint = div()
            .flex_1()
            .min_w_0()
            .truncate()
            .px_2()
            .text_xs()
            .text_color(cx.theme().muted_foreground)
            .child(hint);
        let stop = self.conversation.is_working().then(|| {
            let stop = cx.listener(|chat, _, _, _| chat.conversation.stop());
            Button::new("stop").small().label("Stop").on_click(stop)
        });
        h_flex()
            .gap_2()
            .child(hint)
            .children(self.draw_fill(cx))
            .children(self.draw_hold(cx))
            .children(stop)
            .child(
                Button::new("send")
                    .primary()
                    .small()
                    .icon(IconName::ArrowUp)
                    .label("Send")
                    .disabled(is_empty)
                    .on_click(cx.listener(|chat, _, window, cx| chat.send(window, cx))),
            )
    }

    /// Holds the agent, or lets it go on.
    fn draw_hold(&self, cx: &mut Context<Self>) -> Option<Button> {
        let button = match self.conversation.pace() {
            Pace::Quiet => return None,
            Pace::Working => Button::new("pause")
                .icon(IconName::Pause)
                .label("Pause")
                .tooltip("Ends the current step, and holds then")
                .on_click(cx.listener(|chat, _, _, cx| {
                    chat.conversation.pause();
                    cx.notify();
                })),
            Pace::Pausing | Pace::Paused => Button::new("go-on")
                .icon(IconName::Play)
                .label("Resume")
                .on_click(cx.listener(|chat, _, _, cx| {
                    chat.conversation.go_on();
                    cx.notify();
                })),
        };
        Some(button.small())
    }
}

pub(super) fn message_field(window: &mut Window, cx: &mut Context<Chat>) -> Entity<TextareaState> {
    cx.new(|cx| {
        TextareaState::new(window, cx)
            .auto_grow(2, 12)
            .submit_on_enter(true)
            .placeholder("Message the agent…")
    })
}
