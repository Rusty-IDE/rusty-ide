//! The settings page. An option is a field in `rusty_app::settings`, and a line here.

pub mod model_picker;

use gpui_kit::{
    component::{
        button::Button,
        setting::{
            NumberFieldOptions, SettingField, SettingGroup, SettingItem, SettingPage,
            Settings as Pages,
        },
        IconName, Sizable as _,
    },
    *,
};
use rusty_app::settings::{Appearance, Settings, Theme};

use crate::shared::Shared;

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

    fn appearance(&self) -> SettingPage {
        let themes = [
            ("system", "Like the system"),
            ("dark", "Dark"),
            ("light", "Light"),
        ];
        let themes = themes.map(|(value, label)| (value.into(), label.into()));
        let theme = SettingField::dropdown(
            themes.into(),
            self.shows(|settings| match settings.appearance.theme {
                Theme::System => "system".into(),
                Theme::Dark => "dark".into(),
                Theme::Light => "light".into(),
            }),
            self.changes(|settings, value: SharedString| {
                settings.appearance.theme = match value.as_ref() {
                    "dark" => Theme::Dark,
                    "light" => Theme::Light,
                    _ => Theme::System,
                };
            }),
        );
        let sizes = Appearance::TEXT_SIZES;
        let sizes = NumberFieldOptions {
            min: *sizes.start(),
            max: *sizes.end(),
            ..Default::default()
        };
        let text_size = SettingField::number_input(
            sizes,
            self.shows(|settings| settings.appearance.text_size),
            self.changes(|settings, size| settings.appearance.text_size = size),
        );
        page("Appearance", IconName::Palette).group(
            SettingGroup::new().items([
                SettingItem::new("Colours", theme),
                SettingItem::new("Text size", text_size)
                    .description("Everything in the window grows with it."),
            ]),
        )
    }

    fn agent(&self) -> SettingPage {
        let shared = self.shared.clone();
        let model = SettingField::render(move |_, _, cx| {
            let model = shared.settings.read(cx).model.as_ref();
            let label = model.map_or("Pick a model".into(), |model| model.label.clone());
            let shared = shared.clone();
            Button::new("pick-model")
                .outline()
                .small()
                .label(label)
                .on_click(move |_, window, cx| model_picker::open(&shared, window, cx))
        });
        page("Agent", IconName::Bot).group(
            SettingGroup::new().item(
                SettingItem::new("Model", model)
                    .description("Answers in every chat. API keys are entered there, too."),
            ),
        )
    }

    fn startup(&self) -> SettingPage {
        let last_project = SettingField::switch(
            self.shows(|settings| settings.startup.open_last_project),
            self.changes(|settings, on| settings.startup.open_last_project = on),
        );
        page("Startup", IconName::Play).group(
            SettingGroup::new().item(
                SettingItem::new("Open the last project", last_project)
                    .description("When Rusty starts without a folder."),
            ),
        )
    }
}

fn page(title: &'static str, icon: IconName) -> SettingPage {
    SettingPage::new(title).icon(icon).resettable(false)
}

impl Render for SettingsPage {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex_1()
            .min_h_0()
            .child(Pages::new("settings").pages([self.appearance(), self.agent(), self.startup()]))
    }
}
