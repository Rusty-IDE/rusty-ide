//! Draws the bar with what the user can do when the limit of the provider is reached.

use gpui_kit::{
    component::{
        button::{Button, ButtonVariants as _},
        h_flex, IconName, Sizable as _,
    },
    *,
};
use rusty_app::chats::Stage;

use super::{plan::bar, Chat};

impl Chat {
    /// Only until the user goes on.
    pub(super) fn draw_limit(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let limit = self.conversation.limit()?;
        let at = limit.goes_on();
        let text = match limit.stage {
            Stage::Reached => format!("The chat can go on by itself {at}."),
            Stage::Waits => format!("Goes on by itself {at}, while this chat is open."),
            Stage::Over => {
                "The limit started again while the chat was closed. Should the agent go on?".into()
            }
        };
        let cancel = Button::new("cancel-wait").small().label("Cancel");
        let cancel = cancel.on_click(cx.listener(Self::cancel_wait));
        let go_on = match limit.stage {
            Stage::Reached => {
                let then = Button::new("continue-then").label("Continue then");
                Some(then.on_click(cx.listener(Self::continue_then)))
            }
            Stage::Waits => None,
            Stage::Over => {
                let now = Button::new("continue-now").label("Continue");
                Some(now.on_click(cx.listener(Self::continue_now)))
            }
        };
        let line = h_flex()
            .gap_2()
            .text_sm()
            .child(IconName::Info)
            .child(div().flex_1().min_w_0().child(text))
            .children((limit.stage != Stage::Reached).then_some(cancel))
            .children(go_on.map(|button| button.small().primary()));
        Some(bar(cx).child(line))
    }

    fn continue_then(&mut self, _: &ClickEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.problem = self.conversation.wait_for_limit().err();
        cx.notify();
    }

    fn cancel_wait(&mut self, _: &ClickEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.problem = self.conversation.forget_limit().err();
        cx.notify();
    }

    fn continue_now(&mut self, _: &ClickEvent, window: &mut Window, cx: &mut Context<Self>) {
        match self.conversation.go_on_after_limit() {
            Ok(changes) => self.show(changes, window, cx),
            Err(why) => self.problem = Some(why),
        }
        cx.notify();
    }
}
