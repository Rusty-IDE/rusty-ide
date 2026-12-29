//! Draws what is above the files: the branch, the message, what is unfinished, and the buttons for the whole repository.

use gpui_kit::{
    component::{
        button::{Button, ButtonVariants as _},
        h_flex,
        input::Textarea,
        tooltip::Tooltip,
        v_flex, ActiveTheme as _, Disableable as _, IconName, Sizable as _,
    },
    TestSupportExt as _, *,
};
use rusty_app::git::{List, Order, Unfinished};

use crate::theme;

use super::{branches, Work};

impl Work {
    fn draw_branch(&self, cx: &mut Context<Self>) -> impl IntoElement {
        Button::new("branches")
            .ghost()
            .small()
            .icon(theme::git_icon())
            .label(self.head().to_owned())
            .dropdown_caret(true)
            .tooltip("Branches: switch, create, merge, rebase and delete")
            .disabled(self.is_busy(cx))
            .on_click(cx.listener(|_, _, window, cx| branches::open(&cx.entity(), window, cx)))
    }

    fn draw_history(cx: &mut Context<Self>) -> impl IntoElement {
        Button::new("history")
            .ghost()
            .small()
            .icon(theme::commit_icon())
            .tooltip("History: the commits of this branch")
            .on_click(cx.listener(|work, _, _, cx| work.show_history(None, cx)))
    }

    /// Instead of the commit. Git makes that one itself when everything is solved.
    fn draw_unfinished(&self, unfinished: Unfinished, cx: &mut Context<Self>) -> impl IntoElement {
        let conflicts = self.files(|list| list == List::Conflicts);
        let news = match conflicts.len() {
            0 => "All conflicts are solved.".into(),
            1 => "1 file has conflicts.".into(),
            many => format!("{many} files have conflicts."),
        };
        let give_up = Button::new("give-up")
            .small()
            .label("Give up…")
            .disabled(self.is_busy(cx))
            .on_click(cx.listener(|work, _, window, cx| work.give_up(window, cx)));
        let next = match conflicts.into_iter().next() {
            Some(file) => Button::new("resolve")
                .label("Resolve")
                .on_click(cx.listener(move |work, _, _, cx| cx.emit(work.tab_of(&file)))),
            None => Button::new("finish").label("Finish").on_click(cx.listener(
                |work, _, window, cx| {
                    work.change_files("Finishing…", Order::Finish, window, cx);
                },
            )),
        };
        let next = next.primary().small().flex_1();
        let next = next.disabled(self.is_busy(cx));
        v_flex()
            .id("unfinished")
            .test_support()
            .gap_2()
            .text_sm()
            .child(format!("The {} is not finished. {news}", unfinished.name()))
            .child(h_flex().gap_1().child(next).child(give_up))
    }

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
            .on_click(cx.listener(|work, _, _, cx| work.commit(cx)));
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

    /// How far this branch is ahead of its configured upstream.
    fn draw_ahead(&self, cx: &App) -> impl IntoElement {
        let text = match &self.standing {
            None => "Checking upstream status…".to_owned(),
            Some(standing) => match (&standing.upstream, standing.ahead_behind_known) {
                (Some(upstream), true) => {
                    let count = standing.to_push;
                    let commits = if count == 1 { "commit" } else { "commits" };
                    format!("{count} {commits} ahead of {upstream}")
                }
                (Some(upstream), false) => format!("Ahead count unavailable for {upstream}"),
                (None, _) => "No upstream branch; ahead count unavailable".to_owned(),
            },
        };
        div()
            .id("git-ahead")
            .test_support()
            .aria_label(text.clone())
            .tooltip(|window, cx| {
                Tooltip::new("Compared with the local upstream reference. Fetch to update it; the push destination may differ.").build(window, cx)
            })
            .w_full()
            .min_w_0()
            .whitespace_normal()
            .overflow_hidden()
            .text_xs()
            .text_color(cx.theme().muted_foreground)
            .child(text)
    }

    /// The buttons that need the network.
    fn draw_other_side(&self, cx: &mut Context<Self>) -> [Button; 3] {
        let (to_pull, to_push) = self
            .standing
            .as_ref()
            .map_or((0, 0), |standing| (standing.to_pull, standing.to_push));
        let works = self.is_busy(cx);
        let button = |id: &'static str, hint: &'static str| {
            Button::new(id).small().tooltip(hint).disabled(works)
        };
        let number = |button: Button, count: usize| match count {
            0 => button,
            _ => button.label(count.to_string()),
        };
        let fetch = button("fetch", "Fetch: look what is new on the other side")
            .icon(theme::fetch_icon())
            .on_click(cx.listener(|work, _, _, cx| {
                work.give("Fetching…", Order::Fetch, cx);
            }));
        let pull = button("pull", "Pull: take over what is new on the other side")
            .icon(IconName::ArrowDown)
            .on_click(cx.listener(|work, _, window, cx| {
                work.change_files("Pulling…", Order::Pull, window, cx);
            }));
        let push = button("push", "Push: send your commits to the other side")
            .icon(IconName::ArrowUp)
            .on_click(cx.listener(|work, _, _, cx| {
                work.give("Pushing…", Order::Push, cx);
            }));
        [fetch, number(pull, to_pull), number(push, to_push)]
    }
}

impl Render for Work {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let unfinished = self.standing.as_ref().and_then(|one| one.unfinished);
        let top = v_flex()
            .p_2()
            .gap_2()
            .child(
                h_flex()
                    .child(h_flex().flex_1().min_w_0().child(self.draw_branch(cx)))
                    .child(Self::draw_history(cx)),
            )
            .child(match unfinished {
                Some(unfinished) => self.draw_unfinished(unfinished, cx).into_any_element(),
                None => self.draw_commit(cx).into_any_element(),
            })
            .child(self.draw_ahead(cx))
            .child(self.orders.clone());
        v_flex().size_full().child(top).child(self.draw_files(cx))
    }
}
