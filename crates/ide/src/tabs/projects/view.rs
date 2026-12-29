//! Draws the folders to open.

use std::path::{Path, PathBuf};

use gpui_kit::{
    component::{
        button::{Button, ButtonVariants as _},
        h_flex,
        spinner::Spinner,
        v_flex, ActiveTheme as _, IconName, Sizable as _,
    },
    *,
};
use rusty_app::projects::Place;

use crate::{
    shared::{heading, name_of},
    theme,
};

use super::ProjectsPage;

impl ProjectsPage {
    fn draw_folders(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let folders = self.shared.app.memory.now().folders;
        let has_folders = !folders.is_empty();
        let folders = folders.into_iter().enumerate();
        let folders = folders.map(|(place, folder)| draw_folder(place, folder, cx));
        let folders: Vec<_> = folders.map(IntoElement::into_any_element).collect();
        let pick = Button::new("open")
            .primary()
            .icon(IconName::FolderOpen)
            .label("Open folder…")
            .on_click(cx.listener(|page, _, _, cx| page.pick_folder(cx)));
        v_flex()
            .w(rems(32.))
            .max_w_full()
            .gap_4()
            .child(draw_logo(cx))
            .child(h_flex().child(pick))
            .children(has_folders.then(|| heading("Opened last", cx)))
            .child(v_flex().w_full().children(folders))
    }
}

impl Render for ProjectsPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = match self.place.read(cx).clone() {
            Place::Opening(folder) => draw_opening(&folder).into_any_element(),
            Place::Nowhere | Place::Project(_) => self.draw_folders(cx).into_any_element(),
        };
        v_flex()
            .size_full()
            .items_center()
            .justify_center()
            .p_4()
            .child(body)
    }
}

fn draw_logo(cx: &App) -> impl IntoElement {
    let name = div().text_2xl().font_weight(FontWeight::BOLD);
    h_flex()
        .gap_3()
        .child(theme::logo(cx).size(rems(2.5)))
        .child(name.child("Rusty"))
}

fn draw_folder(place: usize, folder: PathBuf, cx: &mut Context<ProjectsPage>) -> impl IntoElement {
    let (name, path) = (name_of(&folder), folder.display().to_string());
    let open = cx.listener(move |page: &mut ProjectsPage, _: &ClickEvent, _, cx| {
        page.open(folder.clone(), cx);
    });
    h_flex()
        .id(("folder", place))
        .role(Role::Button)
        .aria_label(name.clone())
        .tab_index(0)
        .w_full()
        .gap_3()
        .px_3()
        .py_2()
        .rounded(cx.theme().radius)
        .cursor_pointer()
        .hover(|line| line.bg(cx.theme().accent))
        .on_click(open)
        .child(div().flex_none().child(name))
        .child(
            div()
                .min_w_0()
                .truncate()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(path),
        )
}

fn draw_opening(folder: &Path) -> impl IntoElement {
    h_flex()
        .gap_2()
        .child(Spinner::new().small())
        .child(format!("Opening {}…", name_of(folder)))
}
