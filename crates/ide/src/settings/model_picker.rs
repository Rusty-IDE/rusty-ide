//! Lets the user pick a provider and one of its models, and enter an API key.

use gpui_kit::{
    component::{
        alert::Alert,
        button::{Button, ButtonVariants as _},
        h_flex,
        input::{Input, InputContentType, InputEvent, InputState},
        searchable_list::{SearchableListItem, SearchableVec},
        select::{Select, SelectEvent, SelectState},
        spinner::Spinner,
        v_flex, Disableable as _, IndexPath, Sizable as _, WindowExt as _,
    },
    prelude::FluentBuilder as _,
    *,
};
use rusty_app::{
    models::{OfferedModel, OfferedModels, Provider, SignIn},
    settings::{ChosenModel, Settings},
};

use crate::shared::Shared;

/// Opens it in a dialog. What the user picks becomes the setting.
pub fn open(shared: &Shared, window: &mut Window, cx: &mut App) {
    let picker = cx.new(|cx| ModelPicker::new(shared.clone(), window, cx));
    window.open_dialog(cx, move |dialog, _, _| {
        dialog.title("Model").w(px(440.)).child(picker.clone())
    });
}

/// See the module.
struct ModelPicker {
    shared: Shared,
    provider: &'static Provider,
    providers: Entity<SelectState<Vec<SharedString>>>,
    key: Entity<InputState>,
    models: Entity<SelectState<SearchableVec<Model>>>,
    state: State,
    /// The question to the provider. A new one ends the old one.
    asks: Task<()>,
    _subscriptions: Vec<Subscription>,
}

enum State {
    Loading,
    Loaded(Vec<Model>),
    Problem(String),
}

/// A model in the list.
#[derive(Clone)]
struct Model(OfferedModel);

impl SearchableListItem for Model {
    type Value = String;

    fn title(&self) -> SharedString {
        self.0.label.clone().into()
    }

    fn value(&self) -> &String {
        &self.0.name
    }
}

impl ModelPicker {
    /// Begins with the model that is used now.
    fn new(shared: Shared, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let all = shared.app.models.providers();
        let chosen = shared.settings.read(cx).model.as_ref();
        let place = all
            .iter()
            .position(|provider| chosen.is_some_and(|model| model.provider == provider.name));
        let place = place.unwrap_or_default();
        let labels = all.iter().map(|provider| provider.label.into()).collect();
        let providers =
            cx.new(|cx| SelectState::new(labels, Some(IndexPath::new(place)), window, cx));
        let key = cx.new(|cx| {
            InputState::new(window, cx)
                .masked(true)
                .placeholder("A new key replaces the saved one")
        });
        let models = cx.new(|cx| {
            SelectState::new(SearchableVec::new(Vec::new()), None, window, cx).searchable(true)
        });
        let subscriptions = vec![
            cx.subscribe_in(&providers, window, Self::provider_picked),
            cx.subscribe_in(&key, window, |picker, _, event, window, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    picker.save_key(window, cx);
                }
            }),
            cx.observe(&models, |_, _, cx| cx.notify()),
        ];
        let mut picker = Self {
            provider: &all[place],
            shared,
            providers,
            key,
            models,
            state: State::Loading,
            asks: Task::ready(()),
            _subscriptions: subscriptions,
        };
        picker.ask(None, window, cx);
        picker
    }

    fn provider_picked(
        &mut self,
        _: &Entity<SelectState<Vec<SharedString>>>,
        event: &SelectEvent<Vec<SharedString>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let SelectEvent::Confirm(Some(label)) = event else {
            return;
        };
        let mut all = self.shared.app.models.providers().iter();
        if let Some(provider) = all.find(|provider| provider.label == label.as_ref()) {
            self.provider = provider;
            self.clear_key(window, cx);
            self.ask(None, window, cx);
        }
    }

    fn save_key(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let key = self.key.read(cx).value().trim().to_owned();
        if !key.is_empty() {
            self.clear_key(window, cx);
            self.ask(Some(key), window, cx);
        }
    }

    fn clear_key(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.key.update(cx, |key, cx| key.set_value("", window, cx));
    }

    /// Asks the provider for its models, after saving the key when there is a new one.
    fn ask(&mut self, key: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        self.state = State::Loading;
        cx.notify();
        let (models, provider) = (self.shared.app.models.clone(), self.provider);
        self.asks = cx.spawn_in(window, async move |picker, cx| {
            let answer = async {
                if let Some(key) = key {
                    models.save_key(provider, key).await?;
                }
                models.list(provider).await
            };
            let answer = answer.await;
            let shown = picker.update_in(cx, |picker, window, cx| {
                picker.answered(answer, window, cx);
            });
            // The dialog may be closed already.
            drop(shown);
        });
    }

    fn answered(
        &mut self,
        answer: Result<OfferedModels, String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.notify();
        let list = match answer {
            Ok(list) => list,
            Err(why) => {
                self.state = State::Problem(why);
                return;
            }
        };
        let used = self.shared.settings.read(cx).model.as_ref();
        let used = used.filter(|model| model.provider == self.provider.name);
        let first = used.map(|model| model.name.clone()).or(list.suggested);
        let models: Vec<_> = list.models.into_iter().map(Model).collect();
        self.state = State::Loaded(models.clone());
        let models = SearchableVec::new(models);
        self.models.update(cx, |state, cx| {
            state.set_items(models, window, cx);
            if let Some(first) = first {
                state.set_selected_value(&first, window, cx);
            }
        });
    }

    fn picked(&self, cx: &App) -> Option<ChosenModel> {
        let State::Loaded(models) = &self.state else {
            return None;
        };
        let name = self.models.read(cx).selected_value()?;
        let model = models.iter().find(|model| model.0.name == *name)?;
        Some(ChosenModel {
            provider: self.provider.name.into(),
            name: model.0.name.clone(),
            label: model.0.label.clone(),
        })
    }

    fn draw_key(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let save = cx.listener(|picker, _, window, cx| picker.save_key(window, cx));
        let place = self.shared.app.models.key_place();
        field("API key", &format!("It is saved in {place}.")).child(
            h_flex()
                .gap_2()
                .child(
                    Input::new(&self.key)
                        .content_type(InputContentType::Password)
                        .aria_label("API key"),
                )
                .child(Button::new("save-key").label("Save").on_click(save)),
        )
    }

    fn draw_models(&self) -> AnyElement {
        match &self.state {
            State::Loading => h_flex()
                .gap_2()
                .child(Spinner::new().small())
                .child("Asking for the models…")
                .into_any_element(),
            State::Problem(why) => Alert::warning("problem", why.clone()).into_any_element(),
            State::Loaded(_) => field("Model", "")
                .child(Select::new(&self.models).placeholder("Pick a model"))
                .into_any_element(),
        }
    }
}

impl Render for ModelPicker {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let picked = self.picked(cx);
        let is_nothing_picked = picked.is_none();
        let done = cx.listener(move |picker, _, window, cx| {
            let picked = picked.clone();
            let edit = |settings: &mut Settings| settings.model = picked;
            picker.shared.change_settings(edit, cx);
            window.close_dialog(cx);
        });
        v_flex()
            .gap_4()
            .child(field("Provider", "").child(Select::new(&self.providers)))
            .when(self.provider.sign_in == SignIn::Key, |all| {
                all.child(self.draw_key(cx))
            })
            .child(self.draw_models())
            .child(
                h_flex().justify_end().child(
                    Button::new("use-model")
                        .primary()
                        .label("Use this model")
                        .disabled(is_nothing_picked)
                        .on_click(done),
                ),
            )
    }
}

fn field(label: &'static str, hint: &str) -> Div {
    let hint = (!hint.is_empty()).then(|| div().text_xs().opacity(0.7).child(hint.to_owned()));
    v_flex()
        .gap_1()
        .child(div().text_sm().child(label))
        .children(hint)
}
