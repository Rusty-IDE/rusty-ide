//! What the folders to open are as a tab.

use gpui_kit::{
    component::{Icon, IconName},
    *,
};
use rusty_app::projects::Place;

use crate::{
    mountable::Mountable,
    tabs::{Features, Tab},
};

use super::ProjectsPage;

impl Mountable for ProjectsPage {
    fn title(&self, _: &App) -> SharedString {
        "Projects".into()
    }

    fn icon(&self) -> Icon {
        Icon::new(IconName::FolderOpen)
    }
}

impl Tab for ProjectsPage {
    /// Without a project there is nothing else to show.
    fn features(&self, cx: &App) -> Features {
        Features {
            can_close: matches!(self.place.read(cx), Place::Project(_)),
            ..Features::default()
        }
    }
}
