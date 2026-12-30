//! Lets the user pick a model, in a list that can be searched.
//!
//! # What it does
//! Shows the models of every provider the user is signed in to, grouped by provider, and how hard the picked one thinks. The
//! providers without an account come last, and lead to the integrations. A chat, the settings and the integrations all use it.
//!
//! # State it owns
//! Which model is shown as picked. Whoever uses it keeps the choice: it hears [`Picked`], and says with
//! [`ModelPicker::show`] what to show. [`Setting`] does both for a model among the settings.

mod choices;
mod effort;

use gpui_kit::{
    component::{
        h_flex,
        searchable_list::SearchableVec,
        select::{Select, SelectEvent, SelectState},
        Sizable as _,
    },
    *,
};
use rusty_app::{
    models::{Effort, PickedModel},
    settings::Settings,
};

use crate::shared::Shared;

pub use self::choices::Among;
use self::choices::{Choice, Known, List};

/// The user picked this.
pub struct Picked(pub PickedModel);

/// See the module.
pub struct ModelPicker {
    shared: Shared,
    among: Among,
    picked: Option<PickedModel>,
    /// What the list was made from. It is made again only when that is different.
    known: Known,
    list: Entity<SelectState<List>>,
    _follows: [Subscription; 3],
}

impl EventEmitter<Picked> for ModelPicker {}

impl ModelPicker {
    pub fn new(
        among: Among,
        picked: Option<PickedModel>,
        shared: Shared,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let list = cx.new(|cx| {
            SelectState::new(SearchableVec::new(Vec::new()), None, window, cx).searchable(true)
        });
        let follows = [
            cx.subscribe_in(&list, window, Self::confirmed),
            cx.observe_in(&shared.state, window, |picker, _, window, cx| {
                picker.refresh(window, cx);
            }),
            cx.observe_in(&shared.settings, window, |picker, _, window, cx| {
                picker.refresh(window, cx);
            }),
        ];
        let mut picker = Self {
            shared,
            among,
            picked,
            known: Known::default(),
            list,
            _follows: follows,
        };
        picker.refresh(window, cx);
        picker
    }

    /// Shows another model as the picked one.
    pub fn show(
        &mut self,
        picked: Option<PickedModel>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.picked != picked {
            self.picked = picked;
            self.refresh(window, cx);
        }
    }

    fn refresh(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let known = Known::now(&self.shared, self.among, self.picked.clone(), cx);
        if self.known == known {
            return;
        }
        let list = known.list();
        self.known = known;
        self.list
            .update(cx, |shown, cx| shown.set_items(list, window, cx));
        self.mark_picked(window, cx);
    }

    fn mark_picked(&self, window: &mut Window, cx: &mut Context<Self>) {
        let picked = self.picked.as_ref().map(Choice::from);
        self.list.update(cx, |list, cx| match picked {
            Some(picked) => list.set_selected_value(&picked, window, cx),
            None => list.set_selected_index(None, window, cx),
        });
        cx.notify();
    }

    fn confirmed(
        &mut self,
        _: &Entity<SelectState<List>>,
        SelectEvent::Confirm(choice): &SelectEvent<List>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(Choice::Look(provider)) = choice {
            let provider = provider.clone();
            let state = &self.shared.app.state;
            state.change(|state| state.show_provider = Some(provider));
        }
        let model = choice.as_ref().and_then(|choice| self.known.model(choice));
        match model {
            Some(model) => self.pick(model, window, cx),
            // The model stays as it was, and so does the line that shows it.
            None => self.mark_picked(window, cx),
        }
    }

    fn pick(&mut self, model: PickedModel, window: &mut Window, cx: &mut Context<Self>) {
        self.show(Some(model.clone()), window, cx);
        cx.emit(Picked(model));
    }

    fn pick_effort(&mut self, effort: Option<Effort>, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(PickedModel::One(model)) = self.picked.clone() {
            let model = rusty_app::models::ChosenModel { effort, ..model };
            self.pick(model.into(), window, cx);
        }
    }
}

impl Render for ModelPicker {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let list = Select::new(&self.list)
            .id("model")
            .small()
            .accessibility_label("Model")
            .placeholder("Pick a model")
            .search_placeholder("Search models and providers")
            .menu_width(rems(24.))
            .menu_max_h(rems(26.));
        h_flex()
            .gap_2()
            .child(div().w(rems(13.)).child(list))
            .children(self.draw_effort(cx))
    }
}

/// A model among the settings.
#[derive(Clone, Copy)]
pub struct Setting {
    pub among: Among,
    pub get: fn(&Settings) -> Option<PickedModel>,
    pub set: fn(&mut Settings, PickedModel),
}

impl Setting {
    /// The model that answers in a new chat.
    pub const DEFAULT: Self = Self {
        among: Among::ModelsAndAuto,
        get: |settings| settings.model.clone(),
        set: |settings, model| settings.model = Some(model),
    };

    /// A picker that shows and changes it.
    pub fn picker(self, shared: &Shared, window: &mut Window, cx: &mut App) -> Entity<ModelPicker> {
        let now = (self.get)(shared.settings.read(cx));
        let picker = cx.new(|cx| ModelPicker::new(self.among, now, shared.clone(), window, cx));
        let keeps = shared.clone();
        cx.subscribe(&picker, move |_, Picked(model), cx| {
            keeps.change_settings(|settings| (self.set)(settings, model.clone()), cx);
        })
        // Both live as long as the picker.
        .detach();
        picker.update(cx, |_, cx| {
            cx.observe_in(
                &shared.settings,
                window,
                move |picker, settings, window, cx| {
                    let now = (self.get)(settings.read(cx));
                    picker.show(now, window, cx);
                },
            )
            .detach();
        });
        picker
    }
}
