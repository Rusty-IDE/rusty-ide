//! What the difference is as a tab.

use std::path::Path;

use gpui_kit::{
    component::{Icon, IconName},
    *,
};
use rusty_app::git::List;

use crate::{
    mountable::{Action, Mountable},
    shared::name_of,
    tabs::Tab,
};

use super::Difference;

impl Mountable for Difference {
    fn title(&self, _: &App) -> SharedString {
        let name = name_of(Path::new(&self.file.path));
        match self.file.list {
            List::Conflicts => format!("{name} (conflict)"),
            List::Staged => format!("{name} (staged)"),
            List::Changed => format!("{name} (changes)"),
            List::New => format!("{name} (new)"),
        }
        .into()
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

impl Tab for Difference {}
