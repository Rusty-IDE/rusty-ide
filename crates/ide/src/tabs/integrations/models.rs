//! Whether the models of an integration are known. They are picked in the [list of models](crate::model_picker).

use gpui_kit::{
    component::{
        alert::Alert, button::Button, h_flex, spinner::Spinner, v_flex, IconName, Sizable as _,
    },
    *,
};
use rusty_app::models::Offer;

use crate::shared::heading;

use super::IntegrationsPage;

impl IntegrationsPage {
    /// `None` until somebody is signed in.
    pub(super) fn draw_models(&self, cx: &App) -> Option<Div> {
        let offer = self.shared.state.read(cx).offers.get(&self.chosen.name)?;
        let told = match offer {
            Offer::Asking => h_flex()
                .gap_2()
                .child(Spinner::new().small())
                .child("Asking for the models…"),
            Offer::Problem(why) => v_flex()
                .gap_2()
                .child(Alert::warning("problem", why.clone()))
                .child(h_flex().child(self.draw_again().label("Try again"))),
            Offer::Listed(list) => {
                let count = match list.models.len() {
                    1 => "1 model".into(),
                    many => format!("{many} models"),
                };
                h_flex()
                    .justify_between()
                    .child(format!("{count} in the list of models."))
                    .child(self.draw_again())
            }
        };
        Some(
            v_flex()
                .gap_1()
                .text_sm()
                .child(heading("Models", cx))
                .child(told),
        )
    }

    fn draw_again(&self) -> Button {
        let (offers, provider) = (self.shared.app.accounts.offers.clone(), self.chosen.clone());
        Button::new("ask-again")
            .small()
            .icon(IconName::RefreshCw)
            .tooltip("Ask for the models again")
            .on_click(move |_, _, _| offers.ask(&provider))
    }
}
