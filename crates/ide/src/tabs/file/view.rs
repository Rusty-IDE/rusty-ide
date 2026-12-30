//! Draws a file.

use gpui_kit::{
    component::{
        alert::Alert, button::Button, h_flex, input::Editor, v_flex, ActiveTheme as _, Sizable,
    },
    *,
};
use rusty_app::files::State;

use crate::{AskHere, Save};

use super::FileTab;

impl Render for FileTab {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.shown.read(cx).state.clone();
        let is_read_only = matches!(state, State::Reading | State::ReadOnly(_));
        let body = match &state {
            State::NotShown(why) => div()
                .p_4()
                .child(Alert::error("not-read", why.clone()))
                .into_any_element(),
            _ => Editor::new(&self.text)
                .readonly(is_read_only)
                .bordered(false)
                .size_full()
                .into_any_element(),
        };
        v_flex()
            .size_full()
            .bg(cx.theme().background)
            .on_action(cx.listener(|tab, _: &Save, _, _| tab.editing.save()))
            .on_action(cx.listener(|tab, _: &AskHere, window, cx| tab.ask_here(window, cx)))
            .children(draw_notice(&state, cx))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .overflow_hidden()
                    .child(body)
                    .children(self.draw_chat(window, cx)),
            )
    }
}

/// What the user should know about the file, and can do about it.
fn draw_notice(state: &State, cx: &mut Context<FileTab>) -> Option<Div> {
    let (says, buttons) = match state {
        State::Reading | State::Saved | State::Waits | State::NotShown(_) => return None,
        State::ReadOnly(why) => (SharedString::from(*why), vec![]),
        State::Failed(why) => {
            let again = cx.listener(|tab, _, _, _| tab.editing.save());
            let again = Button::new("save-again").label("Try again").on_click(again);
            (format!("This file is not saved: {why}").into(), vec![again])
        }
        State::Conflict => {
            let mine = cx.listener(|tab, _, _, _| tab.editing.keep_mine());
            let other = cx.listener(|tab, _, _, _| tab.editing.take_other());
            let buttons = vec![
                Button::new("keep-mine")
                    .label("Keep mine")
                    .tooltip("Your text goes into the file. What the other one wrote is lost")
                    .on_click(mine),
                Button::new("take-other")
                    .label("Take the other one")
                    .tooltip("You get what is in the file. You can undo this in the editor")
                    .on_click(other),
            ];
            let says = "Someone else changed or deleted this file while you were typing. \
                        Nothing is saved until you decide.";
            (says.into(), buttons)
        }
    };
    let buttons = buttons.into_iter().map(Sizable::small);
    let notice = h_flex()
        .flex_none()
        .w_full()
        .px_4()
        .py_1()
        .gap_2()
        .text_sm()
        .border_b_1()
        .border_color(cx.theme().border)
        .child(div().flex_1().min_w_0().child(says))
        .children(buttons);
    Some(notice)
}
