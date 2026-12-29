//! What the integrations are as a tab.

use gpui_kit::{component::Icon, *};

use crate::{mountable::Mountable, tabs::Tab, theme};

use super::IntegrationsPage;

impl Mountable for IntegrationsPage {
    fn title(&self, _: &App) -> SharedString {
        "Integrations".into()
    }

    fn icon(&self) -> Icon {
        theme::integrations_icon()
    }
}

impl Tab for IntegrationsPage {}
