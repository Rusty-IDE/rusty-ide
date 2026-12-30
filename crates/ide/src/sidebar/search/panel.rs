//! What the search is as a panel.

use gpui_kit::{
    component::{Icon, IconName},
    *,
};

use crate::{
    mountable::Mountable,
    sidebar::{OpenTab, Panel},
};

use super::SearchPanel;

impl EventEmitter<OpenTab> for SearchPanel {}

impl Mountable for SearchPanel {
    fn title(&self, _: &App) -> SharedString {
        "Search".into()
    }

    fn icon(&self) -> Icon {
        Icon::new(IconName::Search)
    }
}

impl Panel for SearchPanel {
    fn name(&self) -> &'static str {
        "Search"
    }

    /// Lines may be elsewhere now.
    fn read_again(&mut self, cx: &mut Context<Self>) {
        self.search(cx);
    }
}
