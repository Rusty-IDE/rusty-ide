//! Draws the tab, with the selected commit beside the list.

use gpui_kit::{
    component::{button::Button, h_flex, v_flex, ActiveTheme as _, Disableable as _, Sizable as _},
    *,
};
use rusty_app::git::{Commit, Undone};

use super::HistoryTab;

impl HistoryTab {
    fn draw_selected(&self, commit: &Commit, cx: &mut Context<Self>) -> impl IntoElement {
        let lines = match &self.hint {
            Some(hint) => {
                let quiet = cx.theme().muted_foreground;
                let hint = div().p_3().text_sm().text_color(quiet).child(hint.clone());
                hint.into_any_element()
            }
            None => self.lines.draw().into_any_element(),
        };
        v_flex()
            .flex_1()
            .min_w_0()
            .h_full()
            .child(self.draw_about(commit, cx))
            .child(lines)
    }

    fn draw_about(&self, commit: &Commit, cx: &mut Context<Self>) -> impl IntoElement {
        let quiet = cx.theme().muted_foreground;
        let place = if commit.is_only_here {
            ", only on this computer"
        } else {
            ""
        };
        let about = format!(
            "{} by {}, {}{place}",
            commit.short_id(),
            commit.author,
            commit.time
        );
        v_flex()
            .flex_none()
            .p_3()
            .gap_2()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                div()
                    .id("commit-text")
                    .max_h(rems(10.))
                    .overflow_y_scroll()
                    .text_sm()
                    .child(commit.message.clone()),
            )
            .child(div().text_xs().text_color(quiet).child(about))
            .child(
                h_flex()
                    .flex_wrap()
                    .gap_2()
                    .children(self.draw_buttons(commit, cx)),
            )
            .child(self.orders.clone())
    }

    fn draw_buttons(&self, commit: &Commit, cx: &mut Context<Self>) -> Vec<Button> {
        let turn = self.lines.turn_button(cx);
        let turn = turn.on_click(cx.listener(|tab, _, window, cx| tab.turn(window, cx)));
        if self.past.branch.is_some() {
            // The user is somewhere else.
            return vec![turn];
        }
        let busy = self.orders.read(cx).are_busy();
        let button = |id: &'static str, label: &'static str, hint: &'static str| {
            let button = Button::new(id).small().label(label);
            button.tooltip(hint).disabled(busy)
        };
        let hint = "Make a new commit that does the opposite of this one";
        let revert = button("revert", "Revert", hint);
        let revert = revert.on_click(cx.listener(|tab, _, window, cx| tab.revert(window, cx)));
        let mut buttons = vec![turn, revert];
        let is_last = self.all().first() == Some(commit);
        if !is_last {
            let hint = "Reset: take the commits after this one out of the branch, but not out of the files";
            let keep = button("reset-keep", "Go back, keep changes…", hint);
            buttons.push(keep.on_click(cx.listener(|tab, _, window, cx| {
                tab.reset(Undone::Kept, window, cx);
            })));
            let hint = "Reset: make the branch and the files as they were at this commit";
            let drop = button("reset-drop", "Go back, drop changes…", hint);
            buttons.push(drop.on_click(cx.listener(|tab, _, window, cx| {
                tab.reset(Undone::Dropped, window, cx);
            })));
        }
        buttons
    }
}

impl Render for HistoryTab {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tab = h_flex().size_full().items_start().bg(cx.theme().background);
        let hint = match &self.commits {
            None => Some("Reading…"),
            Some(Err(why)) => Some(why.as_str()),
            Some(Ok(_)) => None,
        };
        if let Some(hint) = hint {
            return tab.child(div().p_4().text_sm().child(hint.to_owned()));
        }
        let list = div()
            .w(relative(0.36))
            .max_w(rems(28.))
            .flex_none()
            .h_full()
            .py_1()
            .border_r_1()
            .border_color(cx.theme().border)
            .child(self.draw_commits(cx));
        let commit = self.commit().cloned();
        let commit = commit.map(|commit| self.draw_selected(&commit, cx));
        tab.child(list).children(commit)
    }
}
