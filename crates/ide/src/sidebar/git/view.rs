//! Draws the Git repositories.

use std::path::Path;

use gpui_kit::{
    component::{h_flex, v_flex, ActiveTheme as _, Sizable as _},
    prelude::FluentBuilder as _,
    TestSupportExt as _, *,
};

use crate::{shared::name_of, theme};

use super::Repositories;

impl Repositories {
    fn draw_one(&self, repository: &Path, cx: &App) -> impl IntoElement {
        let inside = repository.strip_prefix(self.project.folder());
        let inside = inside.map(|path| path.display().to_string());
        let icon = theme::git_icon().small();
        let is_selected = self.shared.state.read(cx).repository.as_deref() == Some(repository);
        let (state, selected) = (self.shared.app.state.clone(), repository.to_path_buf());
        let select = move |_: &ClickEvent, _: &mut Window, _: &mut App| {
            state.change(|state| state.repository = Some(selected.clone()));
        };
        let theme = cx.theme();
        let hover = theme.accent;
        h_flex()
            .id(SharedString::from(repository.display().to_string()))
            .test_support()
            .role(Role::Button)
            .aria_label(name_of(repository))
            .aria_selected(is_selected)
            .tab_index(0)
            .mx_1()
            .px_2()
            .py_1()
            .gap_2()
            .text_sm()
            .rounded(theme.radius)
            .cursor_pointer()
            .hover(|line| line.bg(hover))
            .when(is_selected, |line| line.bg(theme.sidebar_accent))
            .on_click(select)
            .child(icon.text_color(cx.theme().primary))
            .child(name_of(repository))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(inside.unwrap_or_default()),
            )
    }
}

impl Render for Repositories {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let found = self.found.read(cx);
        let lines = found.iter().map(|one| self.draw_one(one, cx));
        v_flex()
            .id("repositories")
            .size_full()
            .py_2()
            .overflow_y_scroll()
            .children(lines.collect::<Vec<_>>())
    }
}
