//! Which version this is, and looking for a newer one.

use gpui_kit::{
    component::setting::{SettingField, SettingGroup, SettingItem, SettingPage},
    *,
};
use rusty_app::updates::{Updates, VERSION};

use crate::theme::fetch_icon;

use super::{attempt::Attempt, view::page, SettingsPage};

impl SettingsPage {
    pub(super) fn updates(&self) -> SettingPage {
        let look = self.look_for_update.clone();
        let every_day = SettingField::switch(
            self.shows(|settings| settings.startup.look_for_updates),
            self.changes(|settings, on| settings.startup.look_for_updates = on),
        );
        page("Updates", fetch_icon()).group(
            SettingGroup::new().items([
                SettingItem::new("Look for new versions", every_day).description(
                    "When Rusty starts, and then once a day. Nothing is installed without you.",
                ),
                SettingItem::new(
                    format!("This is Rusty {VERSION}"),
                    SettingField::render(move |_, _, _| look.clone()),
                )
                .layout(Axis::Vertical),
            ]),
        )
    }
}

pub(super) fn look(updates: Updates) -> Attempt {
    Attempt::new("look-for-update", "Check now", move || {
        let updates = updates.clone();
        async move {
            match updates.look().await {
                Ok(true) => "There is a newer version. You can install it above.".into(),
                Ok(false) => "You have the newest version.".into(),
                Err(why) => why,
            }
        }
    })
}
