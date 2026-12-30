//! Draws the bar above a chat.

use gpui_kit::{
    component::{
        button::{Button, ButtonVariants as _},
        h_flex,
        shimmer::ShimmerText,
        ActiveTheme as _, Sizable as _,
    },
    *,
};
use rusty_app::chats::Pace;

use crate::{
    auto_mode,
    tabs::{integrations::picker, State, Tab as _},
    theme,
};

use super::{Chat, ShowRun};

impl Chat {
    /// What the user can pick for the next message, Auto mode, and what the agent is doing.
    pub(super) fn draw_top(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let picks = h_flex()
            .min_w_0()
            .flex_wrap()
            .gap_2()
            .child(self.draw_model(cx))
            .children(self.draw_efforts(cx))
            .child(self.draw_modes(cx))
            .child(self.draw_skills(cx))
            .child(self.draw_workflows(cx));
        // An empty chat has none.
        let show_run = (!self.conversation.items().is_empty()).then(|| {
            Button::new("show-run")
                .ghost()
                .xsmall()
                .icon(theme::runs_icon())
                .label("Show run")
                .on_click(cx.listener(|_, _, _, cx| cx.emit(ShowRun)))
        });
        let state = h_flex()
            .flex_none()
            .gap_3()
            .text_sm()
            .text_color(cx.theme().muted_foreground)
            .children(show_run)
            .child(auto_mode::switch(&self.shared, cx).label("Auto mode"))
            .child(self.draw_state(cx));
        h_flex()
            // Beside another tab there may be no space for one line.
            .min_h(rems(2.25))
            .flex_none()
            .flex_wrap()
            .px_4()
            .py_1()
            .gap_x_3()
            .gap_y_1()
            .justify_between()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(picks)
            .child(state)
    }

    fn draw_model(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let model = self.shared.settings.read(cx).model.as_ref();
        let model = model.map_or("Pick a model".into(), |model| model.label.clone());
        let pick = cx.listener(|chat, _, window, cx| picker::open(&chat.shared, window, cx));
        Button::new("model")
            .outline()
            .small()
            .label(model)
            .dropdown_caret(true)
            .on_click(pick)
    }

    fn draw_state(&self, cx: &App) -> AnyElement {
        match self.state(cx) {
            State::Asks => div()
                .text_color(cx.theme().warning)
                .child("Waits for your answer")
                .into_any_element(),
            State::Working if self.conversation.pace() == Pace::Pausing => {
                ShimmerText::new("Pausing after this step…").into_any_element()
            }
            State::Working => ShimmerText::new("Working…").into_any_element(),
            State::Paused => "Paused".into_any_element(),
            State::Quiet => "Ready".into_any_element(),
        }
    }
}
