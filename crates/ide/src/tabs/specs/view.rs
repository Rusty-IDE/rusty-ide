//! Draws the tab: everything there is on the left, and the selected one beside it.

use gpui_kit::{
    component::{
        button::{Button, ButtonVariants as _},
        h_flex,
        menu::{DropdownMenu as _, PopupMenu, PopupMenuItem},
        v_flex, ActiveTheme as _, IconName, Sizable as _,
    },
    *,
};
use rusty_app::specs::Specs;

use crate::{
    rows::quiet,
    shared::{name_of, path_in},
    theme,
};

use super::SpecsTab;

const ABOUT: &str = "Write down what a change must do before it is built. The agent writes the spec with you, works out the \
    design and the tasks, and builds them one by one. What is finished becomes part of what the project can do. All of it is in \
    Markdown files, so your team can read it. You do not need this for ordinary work: just begin a chat.";

impl SpecsTab {
    fn draw_top(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let title = div().text_2xl().font_weight(FontWeight::BOLD);
        let new = Button::new("new-change")
            .primary()
            .small()
            .icon(IconName::Plus)
            .label("New change…")
            .on_click(cx.listener(|tab, _, window, cx| tab.want_new(window, cx)));
        h_flex()
            .flex_none()
            .px_6()
            .py_4()
            .gap_4()
            .child(title.child("Specs"))
            .child(self.draw_places(cx))
            .child(new)
    }

    fn draw_places(&self, cx: &Context<Self>) -> impl IntoElement {
        let tab = cx.entity();
        Button::new("specs-place")
            .outline()
            .small()
            .icon(theme::git_icon())
            .label(name_of(&self.place))
            .dropdown_caret(true)
            .dropdown_menu(move |menu, _, cx| {
                let menu = menu.max_h(px(420.)).scrollable(true);
                let lines = tab.read(cx).place_lines(&tab, cx);
                lines.into_iter().fold(menu, PopupMenu::item)
            })
    }

    fn place_lines(&self, tab: &Entity<Self>, cx: &App) -> Vec<PopupMenuItem> {
        let lines = self.places(cx).into_iter().map(|place| {
            let name = path_in(self.project.folder(), &place);
            let hint = if Specs::has_some(&place) {
                ""
            } else {
                " (no specs)"
            };
            let tab = tab.clone();
            PopupMenuItem::new(format!("{name}{hint}"))
                .checked(place == self.place)
                .on_click(move |_, _, cx| {
                    tab.update(cx, |tab, cx| tab.pick_place(place.clone(), cx));
                })
        });
        lines.collect()
    }

    fn draw_body(&self, cx: &mut Context<Self>) -> Div {
        let hint = match &self.entries {
            None => "Reading…",
            Some(Err(why)) => why,
            Some(Ok(entries)) if entries.is_empty() => ABOUT,
            Some(Ok(_)) => {
                let entry = self.entry().map(|entry| self.draw_entry(entry, cx));
                return h_flex()
                    .size_full()
                    .items_start()
                    .border_t_1()
                    .border_color(cx.theme().border)
                    .child(self.draw_list(cx))
                    .children(entry);
            }
        };
        quiet(hint.to_owned(), cx).px_6().max_w(rems(48.))
    }
}

impl Render for SpecsTab {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .size_full()
            .bg(cx.theme().background)
            .child(self.draw_top(cx))
            .child(div().flex_1().min_h_0().child(self.draw_body(cx)))
    }
}
