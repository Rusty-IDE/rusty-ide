//! A chat inside a file: it knows the lines it is about, and has only what is needed there.

use std::rc::Rc;

use gpui_kit::{
    component::{
        button::{Button, ButtonVariants as _},
        h_flex, ActiveTheme as _, IconName, Sizable as _,
    },
    *,
};
use rusty_app::chats::Spot;

use super::Chat;

/// Tells where the user is in the file now.
pub type Where = Rc<dyn Fn(&App) -> Spot>;

/// The user wants to close the chat. Only the file around it can.
pub struct Close;

impl EventEmitter<Close> for Chat {}

impl Chat {
    /// Puts the chat into a file.
    pub fn in_file(&mut self, spot: Where, cx: &mut Context<Self>) {
        self.conversation.spot = Some(spot(cx));
        self.spot = Some(spot);
        cx.notify();
    }

    pub fn is_empty(&self) -> bool {
        self.conversation.items().is_empty()
    }

    pub fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.text.update(cx, |text, cx| text.focus(window, cx));
    }

    /// The lines may have moved since the last message.
    pub(super) fn look_where(&mut self, cx: &App) {
        self.conversation.spot = self.spot.as_ref().map(|spot| spot(cx));
    }

    /// The bar above the chat: the lines, the model, and the button to close it. It has no skills, workflows and goals.
    pub(super) fn draw_file_top(&self, spot: &Where, cx: &mut Context<Self>) -> Div {
        let close = Button::new("close-inline-chat")
            .ghost()
            .xsmall()
            .icon(IconName::Close)
            .tooltip("Close. The chat stays in the list of chats")
            .on_click(cx.listener(|_, _, _, cx| cx.emit(Close)));
        h_flex()
            .flex_none()
            .px_3()
            .py_1()
            .gap_3()
            .text_sm()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(div().flex_none().child(spot(cx).label()))
            .child(self.model.clone())
            .child(div().flex_1())
            .text_color(cx.theme().muted_foreground)
            .children(self.draw_show_run(cx))
            .child(self.draw_state(cx))
            .child(close)
    }
}
