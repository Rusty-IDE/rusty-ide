//! What the conflict is as a tab.

use std::path::Path;

use gpui_kit::{component::Icon, *};

use crate::{
    mountable::Mountable,
    shared::name_of,
    tabs::{State, Tab},
    theme,
};

use super::ConflictTab;

impl Mountable for ConflictTab {
    fn title(&self, _: &App) -> SharedString {
        let name = name_of(Path::new(&self.file.path));
        format!("{name} (conflict)").into()
    }

    fn icon(&self) -> Icon {
        theme::conflict_icon()
    }
}

impl Tab for ConflictTab {
    fn state(&self, cx: &App) -> State {
        if self.is_busy(cx) {
            State::Working
        } else {
            State::Quiet
        }
    }

    fn loses(&self, _: &App) -> Option<&'static str> {
        let has_picked = self.picks.iter().any(Option::is_some);
        has_picked.then_some("What you have picked here is not in the file yet.")
    }
}
