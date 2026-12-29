//! What the settings are as a tab.

use gpui_kit::{
    component::{Icon, IconName},
    *,
};

use crate::{mountable::Mountable, tabs::Tab};

use super::SettingsPage;

impl Mountable for SettingsPage {
    fn title(&self, _: &App) -> SharedString {
        "Settings".into()
    }

    fn icon(&self) -> Icon {
        Icon::new(IconName::Settings)
    }
}

impl Tab for SettingsPage {}
