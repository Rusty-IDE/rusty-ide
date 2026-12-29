//! What the Git repositories are as a panel.

use gpui_kit::{component::Icon, *};

use crate::{
    mountable::Mountable,
    sidebar::{OpenTab, Panel},
    theme,
};

use super::Repositories;

impl EventEmitter<OpenTab> for Repositories {}

impl Mountable for Repositories {
    fn icon(&self) -> Icon {
        theme::git_icon()
    }

    fn title(&self, cx: &App) -> SharedString {
        format!("Git repositories ({})", self.found.read(cx).len()).into()
    }
}

impl Panel for Repositories {
    fn name(&self) -> &'static str {
        "Git"
    }
}
