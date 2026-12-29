//! Draws the Git repositories, by the folder they are in.

use gpui_kit::{
    component::{h_flex, tooltip::Tooltip, v_flex, ActiveTheme as _, Icon, IconName, Sizable as _},
    prelude::FluentBuilder as _,
    TestSupportExt as _, *,
};
use rusty_app::git::{grouped, Kind, Repository, Standing};

use crate::{
    shared::{folder_heading, name_of},
    theme,
};

use super::Repositories;

impl Repositories {
    fn draw_group(&self, name: String, all: &[Repository], cx: &App) -> impl IntoElement {
        let heading =
            (!name.is_empty()).then(|| folder_heading(name, cx).truncate().px_3().pt_3().pb_1());
        let lines = all.iter().map(|one| self.draw_one(one, cx));
        v_flex()
            .children(heading)
            .children(lines.collect::<Vec<_>>())
    }

    fn draw_one(&self, repository: &Repository, cx: &App) -> impl IntoElement {
        let folder = repository.folder.clone();
        let is_selected = self.shared.state.read(cx).repository.as_ref() == Some(&folder);
        let (name, state) = (name_of(&folder), self.shared.app.state.clone());
        let id = SharedString::from(folder.display().to_string());
        let path = id.clone();
        let select = move |_: &ClickEvent, _: &mut Window, _: &mut App| {
            state.change(|state| state.repository = Some(folder.clone()));
        };
        let theme = cx.theme();
        let hover = theme.accent;
        v_flex()
            .id(id)
            .test_support()
            .role(Role::Button)
            .aria_label(described(&name, repository))
            .aria_selected(is_selected)
            .tab_index(0)
            .tooltip(move |window, cx| Tooltip::new(path.clone()).build(window, cx))
            .mx_1()
            .px_2()
            .py_1()
            .text_sm()
            .rounded(theme.radius)
            .cursor_pointer()
            .hover(|line| line.bg(hover))
            .when(is_selected, |line| line.bg(theme.sidebar_accent))
            .on_click(select)
            .child(draw_name(name, repository, cx))
            .children(repository.standing.as_ref().map(|how| draw_how(how, cx)))
    }
}

/// The name, and what is to do there.
fn draw_name(name: String, repository: &Repository, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    let kind = match repository.kind {
        Kind::Plain => "",
        Kind::Submodule => "submodule",
        Kind::Worktree => "worktree",
    };
    let standing = repository.standing.iter().flatten().next();
    let numbers = standing.map(|standing| {
        let number = |count: usize, before: &str, color| {
            (count > 0).then(|| div().text_color(color).child(format!("{before}{count}")))
        };
        h_flex()
            .flex_none()
            .gap_2()
            .text_xs()
            .children(number(standing.to_pull, "↓", theme.muted_foreground))
            .children(number(standing.to_push, "↑", theme.muted_foreground))
            .children(number(standing.changed, "", theme.primary))
            .children(number(standing.conflicts, "! ", theme.warning))
    });
    h_flex()
        .gap_2()
        .child(div().min_w_0().truncate().child(name))
        .child(
            div()
                .flex_1()
                .text_xs()
                .text_color(theme.muted_foreground)
                .child(kind),
        )
        .children(numbers)
}

/// The branch, or why the repository could not be read.
fn draw_how(how: &Result<Standing, String>, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    let (icon, text, color) = match how {
        Ok(standing) => (
            theme::git_icon(),
            standing.head.label().to_owned(),
            theme.muted_foreground,
        ),
        Err(why) => (
            Icon::new(IconName::TriangleAlert),
            why.clone(),
            theme.warning,
        ),
    };
    h_flex()
        .gap_1()
        .text_xs()
        .text_color(color)
        .child(icon.xsmall())
        .child(div().min_w_0().truncate().child(text))
}

/// The same for those who do not see it.
fn described(name: &str, repository: &Repository) -> String {
    match &repository.standing {
        None => name.into(),
        Some(Err(why)) => format!("{name}: {why}"),
        Some(Ok(standing)) => format!(
            "{name}, {}, {} changed, {} conflicts, {} to push, {} to pull",
            standing.head.label(),
            standing.changed,
            standing.conflicts,
            standing.to_push,
            standing.to_pull
        ),
    }
}

impl Render for Repositories {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let groups = grouped(self.found.read(cx), self.project.folder()).into_iter();
        let groups = groups.map(|(name, all)| self.draw_group(name, &all, cx));
        let all = v_flex()
            .id("repositories")
            .flex_none()
            // The rest is for the selected one.
            .max_h(relative(0.45))
            .pb_2()
            .overflow_y_scroll()
            .children(groups.collect::<Vec<_>>());
        let work = self.selected(cx).map(|work| {
            div()
                .flex_1()
                .min_h_0()
                .border_t_1()
                .border_color(cx.theme().border)
                .child(work.clone())
        });
        v_flex().size_full().pt_2().child(all).children(work)
    }
}
