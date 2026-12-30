//! The options for the small and special models, see `rusty_app::intelligence`.

use gpui_kit::{
    component::{
        button::{Button, ButtonVariants as _},
        h_flex,
        setting::{NumberFieldOptions, SettingField, SettingGroup, SettingItem, SettingPage},
        IconName, Sizable as _,
    },
    *,
};
use rusty_app::{
    intelligence::{has_jev, Secrets},
    models::PickedModel,
    settings::Settings,
};

use crate::{
    model_picker::{Among, ModelPicker, Setting},
    rows::quiet,
    shared::Shared,
    theme,
};

use super::{view::page, SettingsPage};

/// The models among these options.
pub struct Pickers {
    light: Entity<ModelPicker>,
    standard: Entity<ModelPicker>,
    heavy: Entity<ModelPicker>,
    small: Entity<ModelPicker>,
}

impl Pickers {
    pub fn new(shared: &Shared, window: &mut Window, cx: &mut App) -> Self {
        let mut picker = |get, set| {
            let among = Among::Models;
            Setting { among, get, set }.picker(shared, window, cx)
        };
        Self {
            light: picker(
                |settings| settings.intelligence.levels.light.clone().map(Into::into),
                |settings, model| settings.intelligence.levels.light = model.one().cloned(),
            ),
            standard: picker(
                |settings| {
                    settings
                        .intelligence
                        .levels
                        .standard
                        .clone()
                        .map(Into::into)
                },
                |settings, model| settings.intelligence.levels.standard = model.one().cloned(),
            ),
            heavy: picker(
                |settings| settings.intelligence.levels.heavy.clone().map(Into::into),
                |settings, model| settings.intelligence.levels.heavy = model.one().cloned(),
            ),
            small: picker(
                |settings| {
                    settings
                        .intelligence
                        .small_model
                        .clone()
                        .map(PickedModel::from)
                },
                |settings, model| settings.intelligence.small_model = model.one().cloned(),
            ),
        }
    }
}

impl SettingsPage {
    pub(super) fn intelligence(&self) -> SettingPage {
        page("Intelligence", theme::intelligence_icon()).groups([
            self.auto(),
            self.small_model(),
            self.decisions(),
            self.secrets(),
            self.web_search(),
        ])
    }

    fn auto(&self) -> SettingGroup {
        let jev = SettingField::input(
            self.shows(|settings| settings.intelligence.jev.clone().into()),
            self.changes(|settings, name: SharedString| {
                settings.intelligence.jev = name.trim().into();
            }),
        );
        let level = |title, about: &'static str, picker: &Entity<ModelPicker>| {
            SettingItem::new(title, shown(picker)).description(about)
        };
        let shared = self.shared.clone();
        let state = SettingItem::render(move |_, _, cx| {
            let wants = &shared.settings.read(cx).intelligence;
            let why_not = wants.why_no_auto(shared.state.read(cx));
            let ready = "Auto is ready. It is at the top of the list of models.";
            quiet(why_not.unwrap_or(ready), cx).text_sm()
        });
        let models = &self.models;
        SettingGroup::new()
            .title("Auto")
            .description(
                "JEV, a model that only makes decisions, says how hard each message is. The model you pick for that \
                 level answers it.",
            )
            .items([
                state,
                SettingItem::new("JEV model", jev).description(
                    "Its name at OpenRouter. The usual one is ~typesafe/jev-latest.",
                ),
                level("Light work", "Questions, explanations and small edits.", &models.light),
                level(
                    "Standard work",
                    "A feature or a correction across a few files.",
                    &models.standard,
                ),
                level(
                    "Heavy work",
                    "Design, large changes and mistakes that are hard to find.",
                    &models.heavy,
                ),
            ])
    }

    fn small_model(&self) -> SettingGroup {
        let (shared, small) = (self.shared.clone(), self.models.small.clone());
        let model = SettingField::render(move |_, _, cx| {
            let is_picked = shared.settings.read(cx).intelligence.small_model.is_some();
            let shared = shared.clone();
            let without = is_picked.then(|| {
                Button::new("no-small-model")
                    .ghost()
                    .xsmall()
                    .icon(IconName::Close)
                    .tooltip("Use no small model")
                    .on_click(move |_, _, cx| {
                        let edit =
                            |settings: &mut Settings| settings.intelligence.small_model = None;
                        shared.change_settings(edit, cx);
                    })
            });
            h_flex().gap_1().child(small.clone()).children(without)
        });
        let reading = SettingField::switch(
            self.shows(|settings| settings.intelligence.smart_reading),
            self.changes(|settings, on| settings.intelligence.smart_reading = on),
        );
        let search = SettingField::switch(
            self.shows(|settings| settings.intelligence.smart_search),
            self.changes(|settings, on| settings.intelligence.smart_search = on),
        );
        SettingGroup::new()
            .title("Smart tools")
            .description(
                "A small, cheap model picks what matters, so the one that answers reads less. Without it, the words of \
                 the request decide.",
            )
            .items([
                SettingItem::new("Small model", model)
                    .description("It also shortens long chats, and works for helpers."),
                SettingItem::new("Smart reading", reading)
                    .description("Of long files and web pages, only the parts that matter are read."),
                SettingItem::new("Smart search", search)
                    .description("Searching the code finds what is meant, not only the same words."),
            ])
    }

    fn decisions(&self) -> SettingGroup {
        let decides = SettingField::switch(
            self.shows(|settings| settings.intelligence.decides),
            self.changes(|settings, on| settings.intelligence.decides = on),
        );
        let percent = NumberFieldOptions {
            min: 0.,
            max: 100.,
            step: 5.,
        };
        let sure = SettingField::number_input(
            percent,
            self.shows(|settings| settings.intelligence.sure.into()),
            // The field allows nothing that does not fit.
            self.changes(|settings, sure: f64| settings.intelligence.sure = sure as u8),
        );
        let shared = self.shared.clone();
        let needs = SettingItem::render(move |_, _, cx| {
            let is_missing = !has_jev(shared.state.read(cx));
            let hint = "This needs an API key for OpenRouter, because JEV is asked there.";
            div().children(is_missing.then(|| quiet(hint, cx).text_sm()))
        });
        SettingGroup::new()
            .title("Decisions")
            .description(
                "When there are several reasonable ways, the agent asks JEV which one fits. When JEV is unsure, the agent \
                 looks for more facts, and asks you if that does not help.",
            )
            .items([
                needs,
                SettingItem::new("Ask JEV to decide", decides),
                SettingItem::new("Sure from", sure)
                    .description("In percent. Below it, a decision does not count."),
            ])
    }

    fn secrets(&self) -> SettingGroup {
        const WAYS: [(&str, &str, Secrets); 4] = [
            ("mask", "Hide them from the model", Secrets::Mask),
            ("block", "Do not send the message", Secrets::Block),
            ("warn", "Send them, and tell me", Secrets::Warn),
            ("off", "Do not look for them", Secrets::Off),
        ];
        let options = WAYS.map(|(value, label, _)| (value.into(), label.into()));
        let way = SettingField::dropdown(
            options.into(),
            self.shows(|settings| {
                let now = settings.intelligence.secrets;
                let mut ways = WAYS.into_iter();
                let way = ways.find(|way| way.2 == now);
                way.map(|way| way.0.into()).unwrap_or_default()
            }),
            self.changes(|settings, value: SharedString| {
                if let Some(way) = WAYS.into_iter().find(|way| *way.0 == *value) {
                    settings.intelligence.secrets = way.2;
                }
            }),
        );
        SettingGroup::new().title("Secrets Shield").item(
            SettingItem::new("Passwords and keys", way).description(
                "Rusty looks for them on this computer, in everything a model reads. It knows them by their form, so it can \
                 miss some.",
            ),
        )
    }

    fn web_search(&self) -> SettingGroup {
        let keys = self.search_keys.clone();
        SettingGroup::new()
            .title("Web search")
            .description(
                "The first service with a key searches the web, from top to bottom. Without any key, Exa does it for free, \
                 but often reaches its limit.",
            )
            .item(SettingItem::render(move |_, _, _| keys.clone()))
    }
}

fn shown(picker: &Entity<ModelPicker>) -> SettingField<SharedString> {
    let picker = picker.clone();
    SettingField::render(move |_, _, _| picker.clone())
}
