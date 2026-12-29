//! What the skills and the workflows are as a tab.

use gpui_kit::{component::Icon, *};

use crate::{mountable::Mountable, tabs::Tab, theme};

use super::{Kind, LibraryPage};

impl Mountable for LibraryPage {
    fn title(&self, _: &App) -> SharedString {
        match self.kind {
            Kind::Skills => "Skills",
            Kind::Workflows => "Workflows",
        }
        .into()
    }

    fn icon(&self) -> Icon {
        match self.kind {
            Kind::Skills => theme::skills_icon(),
            Kind::Workflows => theme::workflows_icon(),
        }
    }
}

impl Tab for LibraryPage {}
