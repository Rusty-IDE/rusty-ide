//! Lets the user pick a provider and one of its models, in a dialog.

use gpui_kit::{
    component::{
        select::{Select, SelectEvent, SelectState},
        v_flex, IndexPath, WindowExt as _,
    },
    *,
};
use rusty_app::models::Provider;

use crate::shared::{field, Shared};

use super::{connection::Connection, models::Picked};

/// Opens it. What the user picks becomes the default model.
pub fn open(shared: &Shared, window: &mut Window, cx: &mut App) {
    let picker = cx.new(|cx| ModelPicker::new(shared.clone(), window, cx));
    window.open_dialog(cx, move |dialog, _, _| {
        dialog.title("Model").w(px(480.)).child(picker.clone())
    });
}

/// The provider of the default model, or the first one.
pub fn default_provider(shared: &Shared, cx: &App) -> Provider {
    let chosen = shared.settings.read(cx).model.as_ref();
    let models = &shared.app.models;
    let provider = chosen.and_then(|model| models.provider(&model.provider).ok());
    provider.unwrap_or_else(|| models.providers().swap_remove(0))
}

/// See the module.
struct ModelPicker {
    shared: Shared,
    providers: Entity<SelectState<Vec<SharedString>>>,
    connection: Entity<Connection>,
    _follows: [Subscription; 2],
}

impl ModelPicker {
    fn new(shared: Shared, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (all, first) = (shared.app.models.providers(), default_provider(&shared, cx));
        let place = all.iter().position(|provider| *provider == first);
        let labels = all.into_iter().map(|provider| provider.label.into());
        let labels = labels.collect();
        let providers =
            cx.new(|cx| SelectState::new(labels, place.map(IndexPath::new), window, cx));
        let connection = cx.new(|cx| Connection::new(shared.clone(), first, window, cx));
        let models = connection.read(cx).models.clone();
        let follows = [
            cx.subscribe_in(&providers, window, Self::provider_picked),
            cx.subscribe_in(&models, window, |_, _, _: &Picked, window, cx| {
                window.close_dialog(cx);
            }),
        ];
        Self {
            shared,
            providers,
            connection,
            _follows: follows,
        }
    }

    fn provider_picked(
        &mut self,
        providers: &Entity<SelectState<Vec<SharedString>>>,
        _: &SelectEvent<Vec<SharedString>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // By its place, because two servers can have the same name for people.
        let place = providers.read(cx).selected_index(cx);
        let mut all = self.shared.app.models.providers().into_iter();
        if let Some(provider) = place.and_then(|place| all.nth(place.row)) {
            self.connection
                .update(cx, |connection, cx| connection.show(provider, window, cx));
        }
    }
}

impl Render for ModelPicker {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .gap_4()
            .child(field("Provider", "").child(Select::new(&self.providers)))
            .child(self.connection.clone())
    }
}
