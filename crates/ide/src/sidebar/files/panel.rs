//! What the files are as a panel.

use gpui_kit::{
    component::{Icon, IconName},
    *,
};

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
        vec![Action {
            label: "Read again",
            icon: Icon::new(IconName::RefreshCw),
            run: |files, _, cx| files.read_all(cx),
        }]
    }

    fn mount(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.read_all(cx);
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
