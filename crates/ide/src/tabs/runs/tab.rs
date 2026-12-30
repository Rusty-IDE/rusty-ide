//! What this is as a tab.

use gpui_kit::{
    component::{Icon, IconName},
    *,
};

use crate::{
    mountable::{Action, Mountable},
    tabs::Tab,
    theme,
};

use super::RunsTab;

impl Mountable for RunsTab {
    fn title(&self, _: &App) -> SharedString {
        "Runs".into()
    }

    fn icon(&self) -> Icon {
        theme::runs_icon()
    }

    fn actions(&self) -> Vec<Action<Self>> {
        vec![Action {
            label: "Read again",
            icon: IconName::RefreshCw.into(),
            run: |tab, _, cx| tab.read(cx),
        }]
    }
}

impl Tab for RunsTab {}
