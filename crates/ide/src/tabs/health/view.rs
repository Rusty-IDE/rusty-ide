//! Draws the tab.

use gpui_kit::{
    component::{
        button::{Button, ButtonVariants as _},
        h_flex,
        menu::{DropdownMenu as _, PopupMenu, PopupMenuItem},
        tab::{Tab, TabBar},
        v_flex, ActiveTheme as _, IconName, Sizable as _,
    },
    *,
};
use rusty_app::{analysis::Health, processes::State};

use crate::{shared::name_of, theme};

use super::{parts::quiet, HealthTab, List};

const LISTS: [(List, &str); 5] = [
    (List::Files, "Files"),
    (List::Issues, "Issues"),
    (List::Folders, "Folders"),
    (List::Map, "Map"),
    (List::OverTime, "Over time"),
];

impl HealthTab {
    /// The name, the repository, and how the analysis is.
    fn draw_top(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let works = self.state(cx).filter(|one| one.state.goes_on());
        let how = works.map(|one| quiet(format!("Analysing {}…", one.how_far), cx).text_sm());
        let again = Button::new("analyse-again")
            .ghost()
            .small()
            .icon(IconName::RefreshCw)
            .tooltip("Analyse the code again")
            .loading(
                self.state(cx)
                    .is_some_and(|one| one.state == State::Working),
            )
            .on_click(cx.listener(|tab, _, window, cx| tab.analyse_again(window, cx)));
        h_flex()
            .flex_none()
            .px_6()
            .py_4()
            .gap_4()
            .child(
                div()
                    .text_2xl()
                    .font_weight(FontWeight::BOLD)
                    .child("Code Health"),
            )
            .child(self.draw_repositories(cx))
            .child(again)
            .children(how)
    }

    /// Picks the repository for the whole app, like the Git panel.
    fn draw_repositories(&self, cx: &Context<Self>) -> impl IntoElement {
        let name = self.repository.as_ref();
        let name = name.map_or("No repository".into(), |one| name_of(one));
        let tab = cx.entity();
        Button::new("health-repository")
            .outline()
            .small()
            .icon(theme::git_icon())
            .label(name)
            .dropdown_caret(true)
            .dropdown_menu(move |menu, _, cx| {
                let menu = menu.max_h(px(420.)).scrollable(true);
                let lines = tab.read(cx).repository_lines(&tab);
                lines.into_iter().fold(menu, PopupMenu::item)
            })
    }

    fn repository_lines(&self, tab: &Entity<Self>) -> Vec<PopupMenuItem> {
        let project = self.project.folder();
        let all = self.project.repositories().now().into_iter();
        let lines = all.map(|one| {
            let folder = one.folder;
            // Two of them can have the same name.
            let inside = folder.strip_prefix(project).ok();
            let inside = inside.filter(|inside| !inside.as_os_str().is_empty());
            let label = inside.map_or(name_of(&folder), |inside| inside.display().to_string());
            let tab = tab.clone();
            PopupMenuItem::new(label)
                .checked(self.repository.as_ref() == Some(&folder))
                .on_click(move |_, _, cx| tab.read(cx).pick_repository(folder.clone()))
        });
        lines.collect()
    }

    fn draw_health(&self, health: &Health, cx: &mut Context<Self>) -> Div {
        let shown = LISTS.iter().position(|(list, _)| *list == self.list);
        let lists = TabBar::new("health-lists")
            .underline()
            .selected_index(shown.unwrap_or_default())
            .children(LISTS.map(|(_, name)| Tab::new().label(name)))
            .on_click(cx.listener(|tab, place: &usize, _, cx| {
                tab.show(LISTS[*place].0, cx);
            }));
        let list = match self.list {
            List::Files => self.draw_files(health, cx),
            List::Issues => Self::draw_issues(health, cx),
            List::Folders => Self::draw_folders(health, cx),
            List::Map => self.draw_map(health, cx),
            List::OverTime => self.draw_past(cx),
        };
        let details = self.selected().map(|file| self.draw_details(file, cx));
        let left = v_flex()
            .flex_1()
            .min_w_0()
            .h_full()
            .child(div().flex_none().px_3().child(lists))
            .child(div().flex_1().min_h_0().child(list));
        v_flex()
            .size_full()
            .child(self.draw_summary(health, cx))
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .items_start()
                    .border_t_1()
                    .border_color(cx.theme().border)
                    .child(left)
                    .children(details),
            )
    }
}

impl Render for HealthTab {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = match &self.health {
            Some(health) => self.draw_health(health, cx),
            None => quiet(self.hint(cx), cx).px_6(),
        };
        v_flex()
            .size_full()
            .bg(cx.theme().background)
            .child(self.draw_top(cx))
            .child(div().flex_1().min_h_0().child(body))
    }
}
