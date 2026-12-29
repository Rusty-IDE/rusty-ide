//! What the changes are as a tab.

use gpui_kit::{
    component::{Icon, IconName},
    *,
};

use crate::{
    mountable::{Action, Mountable},
    tabs::Tab,
};

use super::ChangesTab;

impl Mountable for ChangesTab {
    fn title(&self, _: &App) -> SharedString {
        "Changes".into()
    }

    fn icon(&self) -> Icon {
        Icon::new(IconName::Replace)
    }

    fn actions(&self) -> Vec<Action<Self>> {
        vec![Action {
            label: "One column or two",
            icon: Icon::new(IconName::PanelLeft),
            run: Self::turn,
        }]
    }
}

impl Tab for ChangesTab {}
