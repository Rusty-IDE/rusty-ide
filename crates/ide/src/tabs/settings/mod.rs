//! The settings. An option is a field in `rusty_app::settings`, and a line in `view.rs`. `model_picker/` is a dialog, which
//! a chat opens, too. `account/` is the part of it for signing in.

mod account;
pub mod model_picker;
mod tab;
mod view;

use gpui_kit::*;
use rusty_app::settings::Settings;

use crate::shared::Shared;

use self::view::field;

/// See the module.
pub struct SettingsPage {
    shared: Shared,
    _follows_changes: Subscription,
}

impl SettingsPage {
    pub fn new(shared: Shared, cx: &mut Context<Self>) -> Self {
        let follows_changes = cx.observe(&shared.settings, |_, _, cx| cx.notify());
        Self {
            shared,
            _follows_changes: follows_changes,
        }
    }

    /// A field that shows something of the settings.
    fn shows<T: 'static>(&self, what: fn(&Settings) -> T) -> impl Fn(&App) -> T + 'static {
        let settings = self.shared.settings.clone();
        move |cx| what(settings.read(cx))
    }

    /// A field that changes something of the settings.
    fn changes<T: 'static>(&self, how: fn(&mut Settings, T)) -> impl Fn(T, &mut App) + 'static {
        let shared = self.shared.clone();
        move |value, cx| shared.change_settings(|settings| how(settings, value), cx)
    }
}
