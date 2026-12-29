//! Draws the bar with the goal, and what the last review found.

use gpui_kit::{
    component::{button::Button, h_flex, ActiveTheme as _, Disableable as _, Sizable as _},
    *,
};
use rusty_app::chats::GoalWish;

use crate::theme;

use super::{plan::bar, Chat};

impl Chat {
    /// Only while the chat has a goal, or reached it since the last message.
    pub(super) fn draw_goal(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let goal = self.conversation.work().goal()?;
        let is_given_up = self.conversation.wish.goal == Some(GoalWish::GiveUp);
        let (progress, label) = if is_given_up {
            ("Given up with your next message".into(), "Keep it")
        } else {
            (goal.progress, "Give up")
        };
        let give_up = goal.is_open.then(|| self.draw_give_up(label, cx));
        let muted = cx.theme().muted_foreground;
        let text = div().flex_1().min_w_0().truncate();
        let top = h_flex()
            .gap_2()
            .text_sm()
            .child(theme::goal_icon().small())
            .child(text.child(goal.text))
            .child(div().text_color(muted).child(progress))
            .children(give_up);
        let review = goal.review.filter(|_| !is_given_up).map(|review| {
            div()
                .id("review")
                .max_h(rems(6.))
                .overflow_y_scroll()
                .text_sm()
                .text_color(muted)
                .child(review)
        });
        Some(bar(cx).gap_1().child(top).children(review))
    }

    fn draw_give_up(&self, label: &'static str, cx: &mut Context<Self>) -> Button {
        let change = cx.listener(|chat, _, _, cx| {
            let goal = &mut chat.conversation.wish.goal;
            *goal = goal.is_none().then_some(GoalWish::GiveUp);
            cx.notify();
        });
        Button::new("give-up-goal")
            .small()
            .label(label)
            .disabled(self.conversation.is_working())
            .on_click(change)
    }
}
