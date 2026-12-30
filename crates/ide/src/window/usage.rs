//! Shows in the title bar how much of a subscription is left, and everything about it when the user clicks there.

use gpui_kit::{
    component::{
        button::{Button, ButtonVariants as _},
        h_flex,
        popover::Popover,
        v_flex, ActiveTheme as _, Selectable as _, Sizable as _,
    },
    *,
};
use rusty_app::models::{Provider, Told, Usages};

use crate::{
    shared::heading,
    tabs::integrations::usage::{color, draw_told},
};

use super::MainWindow;

impl MainWindow {
    /// `None` when the user has no account with a provider that tells it.
    pub(super) fn draw_usage(&self, cx: &App) -> Option<impl IntoElement> {
        let usages = self.shared.app.usages.clone();
        let provider = usages.looked_at()?;
        let state = self.shared.state.read(cx);
        let told = state
            .usages
            .get(&provider.name)
            .cloned()
            .unwrap_or_default();
        let mut others = usages.providers();
        others.retain(|provider| state.is_signed_in(provider));
        let button = Button::new("usage")
            .ghost()
            .xsmall()
            .child(provider.label.clone())
            .child(draw_short(&told, cx))
            .tooltip("What is left of your subscription");
        let popover = Popover::new("usage-details")
            .anchor(Anchor::TopRight)
            .trigger(button)
            .content(move |_, _, cx| {
                v_flex()
                    .w(rems(24.))
                    .gap_3()
                    .child(heading("Subscriptions", cx))
                    .children(draw_providers(&others, &provider, &usages))
                    .child(draw_told(&told, &provider, &usages, cx))
            });
        Some(popover)
    }
}

fn draw_short(told: &Told, cx: &App) -> Div {
    let theme = cx.theme();
    let tightest = told.usage.as_ref().and_then(|usage| usage.tightest());
    let left = tightest.and_then(|limit| limit.left_percent);
    let (text, color) = match (&told.usage, &told.problem) {
        (_, Some(_)) => ("Not known".into(), theme.warning),
        (Some(usage), None) => {
            let color = left.map_or(theme.muted_foreground, |left| color(left, cx));
            (usage.in_short(), color)
        }
        (None, None) if told.is_asked => ("Checking…".into(), theme.muted_foreground),
        (None, None) => (String::new(), theme.muted_foreground),
    };
    div().text_color(color).child(text)
}

/// To look at another one. With only one, there is nothing to pick.
fn draw_providers(all: &[Provider], shown: &Provider, usages: &Usages) -> Option<Div> {
    let buttons = all.iter().map(|provider| {
        let (usages, wanted) = (usages.clone(), provider.clone());
        Button::new(SharedString::from(format!("usage-of-{}", provider.name)))
            .small()
            .outline()
            .label(provider.label.clone())
            .selected(provider.name == shown.name)
            .on_click(move |_, _, _| {
                // It is only not remembered then.
                drop(usages.look_at(&wanted));
            })
    });
    (all.len() > 1).then(|| h_flex().gap_2().children(buttons))
}
