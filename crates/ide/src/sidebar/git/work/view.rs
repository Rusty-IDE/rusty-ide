//! Draws what is above the files: the branch, the message, what is unfinished, and the buttons for the whole repository.

use gpui_kit::{
    component::{
        button::{Button, ButtonVariants as _},
        h_flex,
        input::Textarea,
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
            .disabled(self.works.is_some())
            .on_click(cx.listener(|_, _, window, cx| branches::open(&cx.entity(), window, cx)))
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
            .disabled(self.works.is_some())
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
        let next = next.disabled(self.works.is_some());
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
            .on_click(cx.listener(|work, _, window, cx| {
                work.change_files("Pulling…", Order::Pull, window, cx);
            }));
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
        let unfinished = self.standing.as_ref().and_then(|one| one.unfinished);
        let top = v_flex()
            .p_2()
            .gap_2()
            .child(h_flex().child(self.draw_branch(cx)))
            .child(match unfinished {
                Some(unfinished) => self.draw_unfinished(unfinished, cx).into_any_element(),
                None => self.draw_commit(cx).into_any_element(),
            })
            .children(self.draw_news(cx));
        v_flex().size_full().child(top).child(self.draw_files(cx))
    }
}
