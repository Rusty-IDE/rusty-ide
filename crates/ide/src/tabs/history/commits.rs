//! Draws the list of the commits.

use std::ops::Range;

use gpui_kit::{
    component::{
        button::{Button, ButtonVariants as _},
        h_flex, v_flex, ActiveTheme as _, Sizable as _,
    },
    prelude::FluentBuilder as _,
    TestSupportExt as _, *,
};
use rusty_app::git::Commit;

use super::HistoryTab;

impl HistoryTab {
    /// Only the commits that are seen are drawn. The last line asks for more.
    pub(super) fn draw_commits(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let count = self.all().len() + usize::from(self.may_have_more());
        let draw = cx.processor(|tab, places: Range<usize>, _, cx| {
            let lines = places.map(|place| match tab.all().get(place) {
                Some(commit) => tab.draw_commit(commit, cx).into_any_element(),
                None => Self::draw_more(cx).into_any_element(),
            });
            lines.collect()
        });
        uniform_list("commits", count, draw).size_full()
    }

    fn draw_more(cx: &Context<Self>) -> impl IntoElement {
        let more = Button::new("more-commits")
            .ghost()
            .small()
            .label("Show older commits")
            .on_click(cx.listener(|tab, _, _, cx| tab.read_more(cx)));
        h_flex().w_full().h_12().px_2().child(more)
    }

    fn draw_commit(&self, commit: &Commit, cx: &Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (hover, quiet) = (theme.accent, theme.muted_foreground);
        let is_selected = self.selected.as_ref() == Some(&commit.id);
        let title = SharedString::from(commit.title().to_owned());
        let id = commit.id.clone();
        let top = h_flex()
            .gap_1()
            .text_sm()
            .child(div().flex_1().min_w_0().truncate().child(title.clone()))
            .children(commit.names.iter().take(3).map(|name| draw_name(name, cx)));
        let about = div()
            .truncate()
            .text_xs()
            .text_color(quiet)
            .child(format!("{}, {}", commit.author, commit.age));
        let line = v_flex()
            .id(SharedString::from(format!("commit {id}")))
            .test_support()
            .role(Role::Button)
            .aria_label(title)
            .aria_selected(is_selected)
            .w_full()
            .h_12()
            .px_2()
            .justify_center()
            .rounded(theme.radius)
            .cursor_pointer()
            .hover(|line| line.bg(hover))
            .when(is_selected, |line| line.bg(theme.sidebar_accent))
            .on_click(cx.listener(move |tab, _, _, cx| tab.select(id.clone(), cx)))
            .child(top)
            .child(about);
        div().w_full().px_1().child(line)
    }
}

/// A branch or a tag.
fn draw_name(name: &str, cx: &App) -> impl IntoElement {
    div()
        .flex_none()
        .max_w(rems(9.))
        .truncate()
        .px_1()
        .text_xs()
        .rounded(cx.theme().radius)
        .border_1()
        .border_color(cx.theme().border)
        .text_color(cx.theme().primary)
        .child(name.to_owned())
}
