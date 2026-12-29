//! Draws the files.

use std::path::{Path, PathBuf};

use gpui_kit::{
    component::{
        h_flex,
        list::ListItem,
        menu::{PopupMenu, PopupMenuItem},
        tree::{tree, TreeEntry},
        ActiveTheme as _, Icon, IconName, Sizable as _,
    },
    *,
};
use rusty_app::files::Kind;

use crate::{sidebar::OpenTab, tabs::What};

use super::FileTree;

impl Render for FileTree {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let files = cx.entity();
        let lines = tree(&self.tree, move |_, entry, selected, _, cx| {
            let line = draw_line(entry, cx).selected(selected);
            if entry.is_folder() {
                return line;
            }
            let (files, path) = (files.clone(), PathBuf::from(entry.item().id.as_ref()));
            line.on_click(move |_, _, cx| {
                let what = What::File(path.clone());
                files.update(cx, |_, cx| cx.emit(OpenTab(what)));
            })
        });
        let files = cx.entity();
        let lines = lines.context_menu(move |_, entry, menu, _, _| {
            let path = PathBuf::from(entry.item().id.as_ref());
            // New things go into the folder, or beside the file.
            let folder = if entry.is_folder() {
                path.clone()
            } else {
                path.parent().unwrap_or(&path).into()
            };
            draw_menu(&files, &path, &folder, menu)
        });
        div().size_full().p_1().child(lines)
    }
}

/// What can be done with a file or folder.
fn draw_menu(files: &Entity<FileTree>, path: &Path, folder: &Path, menu: PopupMenu) -> PopupMenu {
    let item = |label: &'static str, path: &Path, run: Run| {
        let (files, path) = (files.clone(), path.to_owned());
        PopupMenuItem::new(label).on_click(move |_, window, cx| {
            files.update(cx, |_, cx| run(path.clone(), window, cx));
        })
    };
    menu.item(item("New file…", folder, |folder, window, cx| {
        FileTree::want_new(Kind::File, folder, window, cx);
    }))
    .item(item("New folder…", folder, |folder, window, cx| {
        FileTree::want_new(Kind::Folder, folder, window, cx);
    }))
    .separator()
    .item(item("Rename…", path, FileTree::want_to_rename))
    .item(item("Delete…", path, FileTree::want_to_delete))
    .separator()
    .item(item("Open terminal here", folder, |folder, _, cx| {
        cx.emit(OpenTab(What::Terminal(folder)));
    }))
}

type Run = fn(PathBuf, &mut Window, &mut Context<FileTree>);

fn draw_line(entry: &TreeEntry, cx: &App) -> ListItem {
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
    ListItem::new(entry.item().id.clone())
        .py_0p5()
        .pl(indent)
        .child(
            h_flex()
                .gap_2()
                .text_sm()
                .child(Icon::new(icon).small().text_color(color))
                .child(div().truncate().child(entry.item().label.clone())),
        )
}
