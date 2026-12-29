//! The models of an integration. The user picks the default one here.

use gpui_kit::{
    component::{
        alert::Alert,
        button::Button,
        h_flex,
        searchable_list::{SearchableListItem, SearchableVec},
        select::{Select, SelectState},
        spinner::Spinner,
        v_flex, Disableable as _, IconName, Sizable as _,
    },
    *,
};
use rusty_app::{
    models::{OfferedModel, OfferedModels, Provider},
    settings::{ChosenModel, Settings},
};

use crate::shared::{field, Shared};

/// The user picked the default model.
pub struct Picked;

/// See the module.
pub struct ModelsPart {
    shared: Shared,
    provider: Provider,
    models: Entity<SelectState<SearchableVec<Model>>>,
    state: State,
    /// The question to the provider. A new one ends the old one.
    asks: Task<()>,
    _follows: [Subscription; 2],
}

impl EventEmitter<Picked> for ModelsPart {}

enum State {
    /// The user has to sign in first.
    Nothing,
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

impl ModelsPart {
    /// Asks nobody yet.
    pub fn new(
        shared: Shared,
        provider: Provider,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let models = cx.new(|cx| {
            SelectState::new(SearchableVec::new(Vec::new()), None, window, cx).searchable(true)
        });
        Self {
            _follows: [
                cx.observe(&models, |_, _, cx| cx.notify()),
                cx.observe(&shared.settings, |_, _, cx| cx.notify()),
            ],
            shared,
            provider,
            models,
            state: State::Nothing,
            asks: Task::ready(()),
        }
    }

    /// Is about another provider from now on.
    pub fn show(&mut self, provider: Provider, cx: &mut Context<Self>) {
        self.provider = provider;
        self.clear(cx);
    }

    pub fn clear(&mut self, cx: &mut Context<Self>) {
        self.state = State::Nothing;
        self.asks = Task::ready(());
        cx.notify();
    }

    /// Asks the provider for its models.
    pub fn ask(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.state = State::Loading;
        cx.notify();
        let (models, provider) = (self.shared.app.models.clone(), self.provider.clone());
        self.asks = cx.spawn_in(window, async move |part, cx| {
            let answer = models.list(&provider).await;
            let shown = part.update_in(cx, |part, window, cx| part.answered(answer, window, cx));
            // Whoever shows this may be closed already.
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
        let first = self.used(cx).map(|model| model.name).or(list.suggested);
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

    /// The default model, when it is one of these.
    fn used(&self, cx: &App) -> Option<ChosenModel> {
        let used = self.shared.settings.read(cx).model.clone();
        used.filter(|model| model.provider == self.provider.name)
    }

    fn picked(&self, cx: &App) -> Option<ChosenModel> {
        let State::Loaded(models) = &self.state else {
            return None;
        };
        let name = self.models.read(cx).selected_value()?;
        let model = models.iter().find(|model| model.0.name == *name)?;
        Some(ChosenModel {
            provider: self.provider.name.clone(),
            name: model.0.name.clone(),
            label: model.0.label.clone(),
        })
    }

    fn use_picked(&mut self, cx: &mut Context<Self>) {
        let picked = self.picked(cx);
        let edit = |settings: &mut Settings| settings.model = picked;
        self.shared.change_settings(edit, cx);
        cx.emit(Picked);
    }

    fn draw_loaded(&self, count: usize, cx: &mut Context<Self>) -> Div {
        let picked = self.picked(cx);
        let is_used = picked.is_some() && picked == self.used(cx);
        let label = if is_used {
            "This is the default"
        } else {
            "Use as default"
        };
        let hint = match count {
            1 => "1 model".into(),
            many => format!("{many} models"),
        };
        let use_it = Button::new("use-model")
            .label(label)
            .disabled(picked.is_none())
            .on_click(cx.listener(|part, _, _, cx| part.use_picked(cx)));
        let list = Select::new(&self.models).placeholder("Pick a model");
        field("Model", &hint).child(
            h_flex()
                .gap_2()
                .child(div().flex_1().min_w_0().child(list))
                .child(self.draw_again(cx))
                .child(use_it),
        )
    }

    fn draw_again(&self, cx: &mut Context<Self>) -> Button {
        Button::new("ask-again")
            .icon(IconName::RefreshCw)
            .tooltip("Ask for the models again")
            .on_click(cx.listener(|part, _, window, cx| part.ask(window, cx)))
    }
}

impl Render for ModelsPart {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        match &self.state {
            State::Nothing => div(),
            State::Loading => h_flex()
                .gap_2()
                .child(Spinner::new().small())
                .child("Asking for the models…"),
            State::Problem(why) => v_flex()
                .gap_2()
                .child(Alert::warning("problem", why.clone()))
                .child(h_flex().child(self.draw_again(cx).label("Try again"))),
            State::Loaded(models) => self.draw_loaded(models.len(), cx),
        }
    }
}
