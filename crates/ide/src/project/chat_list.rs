//! Draws the list of chats.

use gpui_kit::{
    component::{
        button::{Button, ButtonVariants as _},
        h_flex, v_flex, ActiveTheme as _, IconName, Sizable as _,
    },
    prelude::FluentBuilder as _,
    *,
};
use rusty_app::chats::SavedChat;

use crate::shared::heading;

use super::ProjectPage;

impl ProjectPage {
    pub(super) fn draw_chat_list(&self, cx: &mut Context<Self>) -> impl IntoElement {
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
        let list = v_flex()
            .id("chats")
            .flex_1()
            .min_h_0()
            .p_2()
            .gap_1()
            .overflow_y_scroll()
            .children(hint)
            .children(chats);
        v_flex()
            .w(rems(17.))
            .flex_none()
            .min_h_0()
            .bg(cx.theme().sidebar)
            .border_r_1()
            .border_color(cx.theme().border)
            .child(self.draw_heading(cx))
            .child(list)
    }

    fn draw_heading(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let new = Button::new("new-chat")
            .ghost()
            .xsmall()
            .icon(IconName::Plus)
            .tooltip("New chat")
            .on_click(cx.listener(|page, _, window, cx| page.new_chat(window, cx)));
        h_flex()
            .h(rems(2.75))
            .flex_none()
            .px_3()
            .justify_between()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(heading(format!("Chats ({})", self.saved.len()), cx))
            .child(new)
    }

    fn draw_chat(&self, saved: &SavedChat, cx: &mut Context<Self>) -> impl IntoElement {
        let (id, is_shown) = (saved.id, self.shown == saved.id);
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
            .on_click(cx.listener(move |page, _, window, cx| page.open_chat(id, window, cx)))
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
        let chat = self.chats.get(&saved.id)?.chat.read(cx).conversation();
        let (text, color) = if chat.asks().is_some() {
            ("asks you", cx.theme().warning)
        } else if chat.is_working() {
            ("working", cx.theme().primary)
        } else {
            return None;
        };
        Some(div().text_color(color).child(text))
    }
}
