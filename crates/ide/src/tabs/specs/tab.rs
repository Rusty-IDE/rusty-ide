//! What this is as a tab.

use gpui_kit::{component::Icon, *};

use crate::{mountable::Mountable, tabs::Tab, theme};

use super::SpecsTab;

impl Mountable for SpecsTab {
    fn title(&self, _: &App) -> SharedString {
        "Specs".into()
    }

    fn icon(&self) -> Icon {
        theme::specs_icon()
    }
}

impl Tab for SpecsTab {}
