//! Draws the settings, a page for each section.

use gpui_kit::{
    component::{
        button::Button,
        setting::{
            NumberFieldOptions, SettingField, SettingGroup, SettingItem, SettingPage,
            Settings as Pages,
        },
        v_flex, IconName, Sizable as _,
    },
    *,
};
use rusty_app::settings::{Appearance, Theme};

use super::{model_picker, SettingsPage};

impl SettingsPage {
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
        let company = SettingField::input(
            self.shows(|settings| settings.providers.company_github.clone().into()),
            self.changes(|settings, address: SharedString| {
                settings.providers.company_github = address.trim().into();
            }),
        );
        page("Agent", IconName::Bot).group(
            SettingGroup::new().items([
                SettingItem::new("Model", model)
                    .description("Answers in every chat. You sign in to the providers there, too."),
                SettingItem::new("GitHub of your company", company).description(
                    "Only for Copilot from a company with its own GitHub, such as mine.ghe.com. \
                     Start Rusty again after changing it.",
                ),
            ]),
        )
    }

    fn terminal(&self) -> SettingPage {
        let option = SettingField::switch(
            self.shows(|settings| settings.terminal.option_is_alt),
            self.changes(|settings, on| settings.terminal.option_is_alt = on),
        );
        page("Terminal", IconName::SquareTerminal).group(SettingGroup::new().item(
            SettingItem::new("The option key is Alt", option).description(
                "For shortcuts of the shell. Turn it off when you need the key to type letters \
                     such as @ or [.",
            ),
        ))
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

/// A label above a field in a dialog, with a hint when it is not empty.
pub(super) fn field(label: &'static str, hint: &str) -> Div {
    let hint = (!hint.is_empty()).then(|| div().text_xs().opacity(0.7).child(hint.to_owned()));
    v_flex()
        .gap_1()
        .child(div().text_sm().child(label))
        .children(hint)
}

fn page(title: &'static str, icon: IconName) -> SettingPage {
    SettingPage::new(title).icon(icon).resettable(false)
}

impl Render for SettingsPage {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(Pages::new("settings").pages([
            self.appearance(),
            self.agent(),
            self.terminal(),
            self.startup(),
        ]))
    }
}
