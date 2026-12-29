//! Draws the files.

use std::path::PathBuf;

use gpui_kit::{
    component::{
        h_flex,
        list::ListItem,
        tree::{tree, TreeEntry},
        ActiveTheme as _, Icon, IconName, Sizable as _,
    },
    *,
};

use crate::{sidebar::OpenTab, tabs::What};

use super::FileTree;

impl Render for FileTree {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let files = cx.entity();
        let lines = tree(&self.tree, move |place, entry, selected, _, cx| {
            let line = draw_line(place, entry, cx).selected(selected);
            if entry.is_folder() {
                return line;
            }
            let (files, path) = (files.clone(), PathBuf::from(entry.item().id.as_ref()));
            line.on_click(move |_, _, cx| {
                let what = What::File(path.clone());
                files.update(cx, |_, cx| cx.emit(OpenTab(what)));
            })
        });
        div().size_full().p_1().child(lines)
    }
}

fn draw_line(place: usize, entry: &TreeEntry, cx: &App) -> ListItem {
    let icon = match (entry.is_folder(), entry.is_expanded()) {
        (true, true) => IconName::FolderOpen,
        (true, false) => IconName::Folder,
        (false, _) => IconName::File,
    };
    let color = if entry.is_folder() {
        cx.theme().primary
    } else {
        cx.theme().muted_foreground
    };
    let indent = rems(0.5 + 0.9 * entry.depth() as f32);
    ListItem::new(place).py_0p5().pl(indent).child(
        h_flex()
            .gap_2()
            .text_sm()
            .child(Icon::new(icon).small().text_color(color))
            .child(div().truncate().child(entry.item().label.clone())),
    )
}
