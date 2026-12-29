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

use super::HealthTab;

impl Mountable for HealthTab {
    fn title(&self, _: &App) -> SharedString {
        "Code Health".into()
    }

    fn icon(&self) -> Icon {
        theme::health_icon()
    }

    fn actions(&self) -> Vec<Action<Self>> {
        vec![Action {
            label: "Analyse again",
            icon: Icon::new(IconName::RefreshCw),
            run: Self::analyse_again,
        }]
    }
}

impl Tab for HealthTab {}
