//! Draws the chats.

use gpui_kit::{
    component::{h_flex, v_flex, ActiveTheme as _},
    prelude::FluentBuilder as _,
    *,
};
use rusty_app::chats::SavedChat;

use crate::{
    sidebar::OpenTab,
    tabs::{State, What},
};

use super::ChatList;

impl ChatList {
    fn draw_chat(&self, saved: &SavedChat, cx: &mut Context<Self>) -> impl IntoElement {
        let (id, what) = (saved.id, What::Chat(saved.id));
        let is_shown = self.sides.read(cx).is_in_front(&what, cx);
        let theme = cx.theme();
        let hover = theme.accent;
        v_flex()
            .id(ElementId::Uuid(id.0))
            .role(Role::Button)
            .aria_label(saved.title.clone())
            .aria_selected(is_shown)
            .tab_index(0)
            .w_full()
            .flex_none()
            .gap_1()
            .p_2()
            .border_1()
            .border_color(transparent_black())
            .when(is_shown, |line| line.border_color(theme.primary))
            .rounded(theme.radius_lg)
            .cursor_pointer()
            .hover(|line| line.bg(hover))
            .on_click(cx.listener(move |_, _, _, cx| cx.emit(OpenTab(What::Chat(id)))))
            .child(self.draw_facts(saved, cx))
            .child(
                div()
                    .text_sm()
                    .line_clamp(2)
                    .text_ellipsis()
                    .child(saved.title.clone()),
            )
    }

    /// The small line above the title.
    fn draw_facts(&self, saved: &SavedChat, cx: &App) -> impl IntoElement {
        let count = match saved.messages {
            1 => "1 message".into(),
            more => format!("{more} messages"),
        };
        let left = h_flex()
            .gap_2()
            .child(saved.used.clone())
            .children(self.draw_state(saved, cx));
        h_flex()
            .justify_between()
            .text_xs()
            .text_color(cx.theme().muted_foreground)
            .child(left)
            .child(count)
    }

    /// Whether the agent works in it or waits for the user.
    fn draw_state(&self, saved: &SavedChat, cx: &App) -> Option<impl IntoElement> {
        let in_tab = self.sides.read(cx).state(&What::Chat(saved.id), cx);
        // One that is in a file has no tab.
        let works = self.shared.state.read(cx).working.contains(&saved.id);
        let state = in_tab.or(works.then_some(State::Working))?;
        let (text, color) = match state {
            State::Asks => ("asks you", cx.theme().warning),
            State::Working => ("working", cx.theme().primary),
            State::Paused => ("paused", cx.theme().muted_foreground),
            State::Quiet => return None,
        };
        Some(div().text_color(color).child(text))
    }
}

impl Render for ChatList {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let chats = self.saved.iter().map(|saved| self.draw_chat(saved, cx));
        let chats: Vec<_> = chats.map(IntoElement::into_any_element).collect();
        let hint = chats.is_empty().then(|| {
            div()
                .p_4()
                .text_sm()
                .text_center()
                .text_color(cx.theme().muted_foreground)
                .child("No chats yet. The first message starts one.")
        });
        v_flex()
            .id("chats")
            .size_full()
            .p_2()
            .gap_1()
            .overflow_y_scroll()
            .children(hint)
            .children(chats)
    }
}
