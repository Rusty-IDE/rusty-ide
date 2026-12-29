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
        v_flex, Disableable as _, IndexPath, Sizable as _,
    },
    prelude::FluentBuilder as _,
    *,
};
use rusty_core::{models::ModelList, protocol::Secret};

use crate::{
    agent::{Project, Provider, SignIn, PROVIDERS},
    settings::ChosenModel,
};

/// See the module. It emits the model when the user has picked one.
pub struct ModelPicker {
    project: Project,
    provider: &'static Provider,
    chosen: Option<ChosenModel>,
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
struct Model {
    name: String,
    label: SharedString,
}

impl SearchableListItem for Model {
    type Value = String;

    fn title(&self) -> SharedString {
        self.label.clone()
    }

    fn value(&self) -> &String {
        &self.name
    }
}

impl EventEmitter<ChosenModel> for ModelPicker {}

impl ModelPicker {
    /// Begins with the model that is used now.
    pub fn new(
        project: Project,
        chosen: Option<ChosenModel>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let provider = chosen
            .as_ref()
            .and_then(|model| Provider::named(&model.provider));
        let provider = provider.unwrap_or(&PROVIDERS[0]);
        let providers = cx.new(|cx| all_providers(provider, window, cx));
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
            project,
            provider,
            chosen,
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
        let mut providers = PROVIDERS.iter();
        if let Some(provider) = providers.find(|provider| provider.label == label.as_ref()) {
            self.provider = provider;
            self.clear_key(window, cx);
            self.ask(None, window, cx);
        }
    }

    fn save_key(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let key = self.key.read(cx).value().trim().to_owned();
        if !key.is_empty() {
            self.clear_key(window, cx);
            self.ask(Some(Secret::new(key)), window, cx);
        }
    }

    fn clear_key(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.key.update(cx, |key, cx| key.set_value("", window, cx));
    }

    /// Asks the provider for its models, after saving the key when there is a new one.
    fn ask(&mut self, key: Option<Secret>, window: &mut Window, cx: &mut Context<Self>) {
        self.state = State::Loading;
        cx.notify();
        let (project, provider) = (self.project.clone(), self.provider);
        self.asks = cx.spawn_in(window, async move |picker, cx| {
            let answer = async {
                if let Some(key) = key {
                    project.save_key(provider, key).await?;
                }
                project.models(provider).await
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
        answer: Result<ModelList, String>,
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
        let used = self.chosen.as_ref();
        let used = used.filter(|model| model.provider == self.provider.name);
        let first = used.map(|model| model.name.clone());
        let first = first.or(list.suggested.map(|name| name.0));
        let models = list.models.into_iter().map(|model| Model {
            name: model.name.0,
            label: model.label.into(),
        });
        let models: Vec<_> = models.collect();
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
        let model = models.iter().find(|model| model.name == *name)?;
        Some(ChosenModel {
            provider: self.provider.name.into(),
            name: model.name.clone(),
            label: model.label.to_string(),
        })
    }

    fn draw_key(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let save = cx.listener(|picker, _, window, cx| picker.save_key(window, cx));
        field("API key", "It is saved in the Keychain of this Mac.").child(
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
        let done = cx.listener(move |_, _, _, cx| {
            if let Some(picked) = picked.clone() {
                cx.emit(picked);
            }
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

fn all_providers(
    chosen: &Provider,
    window: &mut Window,
    cx: &mut Context<SelectState<Vec<SharedString>>>,
) -> SelectState<Vec<SharedString>> {
    let labels = PROVIDERS.iter().map(|provider| provider.label.into());
    let row = PROVIDERS.iter().position(|provider| provider == chosen);
    SelectState::new(labels.collect(), row.map(IndexPath::new), window, cx)
}

fn field(label: &'static str, hint: &'static str) -> Div {
    let hint = (!hint.is_empty()).then(|| div().text_xs().opacity(0.7).child(hint));
    v_flex()
        .gap_1()
        .child(div().text_sm().child(label))
        .children(hint)
}
