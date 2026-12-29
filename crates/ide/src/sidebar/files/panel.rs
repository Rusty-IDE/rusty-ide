//! What the files are as a panel.

use gpui_kit::{
    component::{Icon, IconName},
    *,
};
use rusty_app::files::Kind;

use crate::{
    mountable::{Action, Mountable},
    shared::name_of,
    sidebar::{OpenTab, Panel},
    theme,
};

use super::FileTree;

impl EventEmitter<OpenTab> for FileTree {}

impl Mountable for FileTree {
    fn icon(&self) -> Icon {
        theme::files_icon()
    }

    fn title(&self, _: &App) -> SharedString {
        name_of(self.project.folder()).into()
    }

    fn actions(&self) -> Vec<Action<Self>> {
        vec![
            Action {
                label: "New file",
                icon: theme::new_file_icon(),
                run: |files, window, cx| files.new_at_top(Kind::File, window, cx),
            },
            Action {
                label: "New folder",
                icon: theme::new_folder_icon(),
                run: |files, window, cx| files.new_at_top(Kind::Folder, window, cx),
            },
            Action {
                label: "Read again",
                icon: Icon::new(IconName::RefreshCw),
                run: |files, _, cx| files.read_all(cx),
            },
        ]
    }

    fn mount(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.read_all(cx);
        self.watch(cx);
    }
}

impl Panel for FileTree {
    fn name(&self) -> &'static str {
        "Files"
    }

    fn read_again(&mut self, cx: &mut Context<Self>) {
        self.read_all(cx);
    }
}
