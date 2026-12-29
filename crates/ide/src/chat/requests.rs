//! Draws what the agent asks, with the answers to pick.

use gpui_kit::{
    component::{
        button::{Button, ButtonVariants as _},
        h_flex, v_flex, ActiveTheme as _, Sizable as _,
    },
    prelude::FluentBuilder as _,
    *,
};
use rusty_app::chats::{Ask, Choice};

use super::Chat;

impl Chat {
    /// What waits for an answer. The next one follows when it is answered.
    pub(super) fn draw_request(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let Ask {
            title,
            details,
            warning,
            choices,
            takes_text,
        } = self.conversation.asks()?.clone();
        let theme = cx.theme();
        let small = |text: String| div().text_sm().child(text);
        let hint = "Or write your own answer below.";
        let card = v_flex()
            .id("request")
            .w_full()
            .max_h(rems(24.))
            .overflow_y_scroll()
            .p_3()
            .gap_3()
            .bg(theme.sidebar)
            .border_1()
            .border_color(theme.warning)
            .rounded(theme.radius_lg)
            .child(title)
            .when(!details.is_empty(), |card| {
                card.child(small(details).font_family(theme.mono_font_family.clone()))
            })
            .children(warning.map(|text| small(text.into()).text_color(theme.danger)))
            .child(draw_choices(choices, cx));
        Some(card.when(takes_text, |card| {
            card.child(small(hint.into()).text_color(cx.theme().muted_foreground))
        }))
    }
}

/// Side by side, or below each other when there is something to read about them.
fn draw_choices(choices: Vec<Choice>, cx: &mut Context<Chat>) -> Div {
    let explained = choices.iter().any(|choice| !choice.explanation.is_empty());
    let choices = choices.into_iter().enumerate().map(|(place, choice)| {
        let button = Button::new(("choice", place))
            .small()
            .label(choice.label)
            .when(place == 0, |button| button.primary())
            .on_click(cx.listener(move |chat, _, window, cx| {
                chat.pick(place, window, cx);
            }));
        let explanation = div()
            .text_sm()
            .text_color(cx.theme().muted_foreground)
            .child(choice.explanation);
        v_flex()
            .items_start()
            .gap_1()
            .child(button)
            .when(explained, |choice| choice.child(explanation))
    });
    let choices: Vec<_> = choices.collect();
    let list = if explained { v_flex() } else { h_flex() };
    list.gap_2().flex_wrap().children(choices)
}
