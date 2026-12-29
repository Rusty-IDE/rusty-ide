//! Draws what is above the files: the message, and the buttons for the whole repository.

use gpui_kit::{
    component::{
        button::{Button, ButtonVariants as _},
        h_flex,
        input::Textarea,
        v_flex, ActiveTheme as _, Disableable as _, IconName, Sizable as _,
    },
    TestSupportExt as _, *,
};
use rusty_app::git::Order;

use crate::theme;

use super::Work;

impl Work {
    fn draw_commit(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let label = match self.unstaged_to_commit().len() {
            0 => "Commit".into(),
            all => format!("Commit all ({all})"),
        };
        let commit = Button::new("commit")
            .primary()
            .small()
            .flex_1()
            .label(label)
            .disabled(!self.can_commit(cx))
            .on_click(cx.listener(|work, _, window, cx| work.commit(window, cx)));
        v_flex()
            .gap_2()
            .child(
                div()
                    .id("commit-message")
                    .test_support()
                    .child(Textarea::new(&self.message).aria_label("Commit message")),
            )
            .child(
                h_flex()
                    .gap_1()
                    .child(commit)
                    .children(self.draw_other_side(cx)),
            )
    }

    /// The buttons that need the network.
    fn draw_other_side(&self, cx: &mut Context<Self>) -> [Button; 3] {
        let (to_pull, to_push) = self
            .standing
            .as_ref()
            .map_or((0, 0), |standing| (standing.to_pull, standing.to_push));
        let works = self.works.is_some();
        let button = |id: &'static str, hint: &'static str| {
            Button::new(id).small().tooltip(hint).disabled(works)
        };
        let number = |button: Button, count: usize| match count {
            0 => button,
            _ => button.label(count.to_string()),
        };
        let fetch = button("fetch", "Fetch: look what is new on the other side")
            .icon(theme::fetch_icon())
            .on_click(cx.listener(|work, _, window, cx| {
                work.give("Fetching…", Order::Fetch, window, cx);
            }));
        let pull = button("pull", "Pull: take over what is new on the other side")
            .icon(IconName::ArrowDown)
            .on_click(cx.listener(|work, _, window, cx| work.pull(window, cx)));
        let push = button("push", "Push: send your commits to the other side")
            .icon(IconName::ArrowUp)
            .on_click(cx.listener(|work, _, window, cx| {
                work.give("Pushing…", Order::Push, window, cx);
            }));
        [fetch, number(pull, to_pull), number(push, to_push)]
    }

    /// What Git does now, or why it did not work.
    fn draw_news(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let news = div().id("git-news").text_xs();
        if let Some(what) = self.works {
            let quiet = cx.theme().muted_foreground;
            return Some(news.text_color(quiet).child(what));
        }
        let why = self.problem.clone()?;
        let put_away = Button::new("put-away-problem")
            .ghost()
            .xsmall()
            .icon(IconName::Close)
            .tooltip("Put away")
            .on_click(cx.listener(|work, _, _, cx| {
                work.problem = None;
                cx.notify();
            }));
        let why = h_flex()
            .items_start()
            .child(div().flex_1().min_w_0().child(why))
            .child(put_away);
        Some(
            news.max_h(rems(10.))
                .overflow_y_scroll()
                .text_color(cx.theme().danger)
                .child(why),
        )
    }
}

impl Render for Work {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let top = v_flex()
            .p_2()
            .gap_2()
            .child(self.draw_commit(cx))
            .children(self.draw_news(cx));
        v_flex().size_full().child(top).child(self.draw_files(cx))
    }
}
