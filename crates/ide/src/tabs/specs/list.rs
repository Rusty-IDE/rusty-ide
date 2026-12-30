//! Draws the list with everything there is.

use gpui_kit::{
    component::{v_flex, ActiveTheme as _},
    prelude::FluentBuilder as _,
    TestSupportExt as _, *,
};
use rusty_app::specs::{Entry, Kind};

use crate::{rows::quiet, shared::heading};

use super::SpecsTab;

/// The groups, in the order of the entries.
fn group(entry: &Entry) -> &'static str {
    match entry.kind {
        Kind::Project => "About",
        Kind::Change(_) => "Changes",
        Kind::Capability => "What it can do",
        Kind::Archived => "Archive",
    }
}

impl SpecsTab {
    pub(super) fn draw_list(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let groups = self.all().chunk_by(|one, next| group(one) == group(next));
        let groups = groups.map(|entries| {
            let lines = entries.iter().map(|entry| self.draw_line(entry, cx));
            let lines: Vec<_> = lines.collect();
            let heading = heading(group(&entries[0]), cx).px_3().pb_1();
            v_flex().child(heading).children(lines)
        });
        let groups: Vec<_> = groups.collect();
        v_flex()
            .id("specs-list")
            .w(relative(0.28))
            .max_w(rems(22.))
            .flex_none()
            .h_full()
            .overflow_y_scroll()
            .p_3()
            .gap_5()
            .border_r_1()
            .border_color(cx.theme().border)
            .children(groups)
    }

    fn draw_line(&self, entry: &Entry, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let is_selected = self.selected.as_ref() == Some(&entry.folder);
        let how_far = entry.change().map(|change| {
            let tasks = match change.tasks {
                0 => String::new(),
                all => format!(" · {} of {all} tasks", change.done),
            };
            let how_far = format!("{}{tasks}", change.status.label());
            quiet(how_far, cx).text_xs()
        });
        let theme = cx.theme();
        let hover = theme.accent;
        let folder = entry.folder.clone();
        v_flex()
            .id(SharedString::from(format!("spec {}", entry.title)))
            .test_support()
            .role(Role::Button)
            .aria_label(entry.title.clone())
            .px_3()
            .py_1()
            .rounded(theme.radius)
            .cursor_pointer()
            .text_sm()
            .when(is_selected, |line| line.bg(theme.sidebar_accent))
            .hover(|line| line.bg(hover))
            .child(div().truncate().child(entry.title.clone()))
            .children(how_far)
            .on_click(cx.listener(move |tab, _, _, cx| tab.select(folder.clone(), cx)))
    }
}
