//! What the history is as a tab.

use gpui_kit::{component::Icon, *};

use crate::{
    mountable::{Action, Mountable},
    shared::name_of,
    tabs::Tab,
    theme,
};

use super::HistoryTab;

impl Mountable for HistoryTab {
    fn title(&self, _: &App) -> SharedString {
        let name = name_of(&self.past.repository);
        match &self.past.branch {
            Some(branch) => format!("History of {name}, {branch}"),
            None => format!("History of {name}"),
        }
        .into()
    }

    fn icon(&self) -> Icon {
        theme::commit_icon()
    }

    fn actions(&self) -> Vec<Action<Self>> {
        vec![Action {
            label: "One column or two",
            icon: Icon::new(gpui_kit::component::IconName::PanelLeft),
            run: Self::turn,
        }]
    }
}

impl Tab for HistoryTab {}
