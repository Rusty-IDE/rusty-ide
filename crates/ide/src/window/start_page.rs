//! Draws the start page.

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

use crate::{shared::heading, theme};

use super::{name_of, MainWindow};

impl MainWindow {
    pub(super) fn draw_start(&self, cx: &mut Context<Self>) -> AnyElement {
        let folders = self.shared.app.memory.now().folders;
        let has_folders = !folders.is_empty();
        let folders = folders.into_iter().enumerate();
        let folders = folders.map(|(place, folder)| draw_folder(place, folder, cx));
        let folders: Vec<_> = folders.map(IntoElement::into_any_element).collect();
        let recent = heading("Opened last", cx);
        let logo = h_flex()
            .gap_3()
            .child(theme::logo(cx).size(rems(2.5)))
            .child(
                div()
                    .text_2xl()
                    .font_weight(FontWeight::BOLD)
                    .child("Rusty"),
            );
        let pick = cx.listener(|main, _, _, cx| main.pick_folder(cx));
        let page = v_flex()
            .w(rems(32.))
            .max_w_full()
            .gap_4()
            .child(logo)
            .child(
                h_flex().child(
                    Button::new("open")
                        .primary()
                        .icon(IconName::FolderOpen)
                        .label("Open folder…")
                        .on_click(pick),
                ),
            )
            .children(has_folders.then_some(recent))
            .child(v_flex().w_full().children(folders));
        centered().child(page).into_any_element()
    }
}

fn draw_folder(place: usize, folder: PathBuf, cx: &mut Context<MainWindow>) -> impl IntoElement {
    let (name, path) = (name_of(&folder), folder.display().to_string());
    let open = cx.listener(move |main: &mut MainWindow, _: &ClickEvent, _, cx| {
        main.open(folder.clone(), cx);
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

/// While a folder is being opened.
pub fn draw_opening(folder: &Path) -> AnyElement {
    let line = h_flex()
        .gap_2()
        .child(Spinner::new().small())
        .child(format!("Opening {}…", name_of(folder)));
    centered().child(line).into_any_element()
}

fn centered() -> Div {
    v_flex()
        .flex_1()
        .min_h_0()
        .items_center()
        .justify_center()
        .p_4()
}
