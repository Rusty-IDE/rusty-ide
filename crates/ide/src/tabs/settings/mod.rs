//! The settings. An option is a field in `rusty_app::settings`, and a line in `view.rs` or, when it is about small and special
//! models or notifications, in the file with that name.

mod intelligence;
mod notifications;
mod search_keys;
mod tab;
mod view;

use gpui_kit::*;
use rusty_app::settings::Settings;

use crate::{
    model_picker::{ModelPicker, Setting},
    shared::Shared,
};

use self::{intelligence::Pickers, notifications::TryOut, search_keys::SearchKeysPart};

/// See the module.
pub struct SettingsPage {
    shared: Shared,
    default_model: Entity<ModelPicker>,
    models: Pickers,
    search_keys: Entity<SearchKeysPart>,
    try_out: Entity<TryOut>,
    _follows: [Subscription; 2],
}

impl SettingsPage {
    pub fn new(shared: Shared, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            _follows: [
                cx.observe(&shared.settings, |_, _, cx| cx.notify()),
                cx.observe(&shared.state, |_, _, cx| cx.notify()),
            ],
            default_model: Setting::DEFAULT.picker(&shared, window, cx),
            models: Pickers::new(&shared, window, cx),
            search_keys: cx.new(|cx| SearchKeysPart::new(shared.clone(), window, cx)),
            try_out: cx.new(|_| TryOut::new(shared.app.notifications.clone())),
            shared,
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
