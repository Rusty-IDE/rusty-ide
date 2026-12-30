//! How much of a subscription is used. The title bar shows the same.

use gpui_kit::{
    component::{
        alert::Alert,
        button::{Button, ButtonVariants as _},
        h_flex,
        progress::Progress,
        v_flex, ActiveTheme as _, IconName, Sizable as _,
    },
    *,
};
use rusty_app::models::{Limit, Provider, Told, Usages};

use crate::{rows::quiet, shared::heading};

use super::IntegrationsPage;

/// From how many percent left on the user is told with a colour.
const LITTLE: f64 = 30.;
const ALMOST_NOTHING: f64 = 10.;

impl IntegrationsPage {
    /// `None` when the provider does not tell.
    pub(super) fn draw_usage(&self, cx: &App) -> Option<Div> {
        let state = self.shared.state.read(cx);
        let told = state.usages.get(&self.chosen.name)?;
        let is_shown = state.is_signed_in(&self.chosen);
        is_shown.then(|| {
            v_flex()
                .gap_2()
                .child(heading("Subscription", cx))
                .child(draw_told(told, &self.chosen, &self.shared.app.usages, cx))
        })
    }
}

/// Everything a provider told, and how old that is.
pub fn draw_told(told: &Told, provider: &Provider, usages: &Usages, cx: &App) -> Div {
    let usage = told.usage.as_ref();
    let subscription = usage.and_then(|usage| usage.subscription.clone());
    let limits = usage.into_iter().flat_map(|usage| &usage.limits);
    let limits = limits.enumerate();
    let limits = limits.map(|(place, limit)| draw_limit(place, limit, cx));
    let problem = told.problem.as_ref();
    let problem = problem.map(|why| {
        let why = format!("Your usage is not known: {why}");
        Alert::warning("usage-problem", why)
    });
    v_flex()
        .gap_3()
        .children(subscription)
        .children(limits)
        .children(problem)
        .child(draw_age(told, provider, usages, cx))
}

fn draw_limit(place: usize, limit: &Limit, cx: &App) -> Div {
    let left = limit.left_percent.map(|left| format!("{left:.0}% left"));
    let amounts = Some(limit.amounts.clone()).filter(|amounts| !amounts.is_empty());
    let told: Vec<_> = left.into_iter().chain(amounts).collect();
    let bar = limit.left_percent.map(|left| {
        Progress::new(("left", place))
            .value(left as f32)
            .color(color(left, cx))
            .accessibility_label(limit.label.clone())
    });
    let again = limit.starts_again.as_ref();
    let again = again.map(|day| quiet(format!("Starts again {day}"), cx).text_xs());
    v_flex()
        .gap_1()
        .text_sm()
        .child(
            h_flex()
                .justify_between()
                .gap_3()
                .child(limit.label.clone())
                .child(quiet(told.join(" · "), cx)),
        )
        .children(bar)
        .children(again)
}

fn draw_age(told: &Told, provider: &Provider, usages: &Usages, cx: &App) -> Div {
    let age = match (told.is_asked, told.at.as_str()) {
        (true, _) => "Asking…".into(),
        (false, "") => "Not known yet".into(),
        (false, at) => format!("As of {at}"),
    };
    let (usages, asked) = (usages.clone(), provider.clone());
    let again = Button::new("ask-usage-again")
        .ghost()
        .xsmall()
        .icon(IconName::RefreshCw)
        .tooltip("Ask again")
        .loading(told.is_asked)
        .on_click(move |_, _, _| usages.ask(&asked));
    let page = provider.usage_page().map(|page| {
        Button::new("usage-page")
            .link()
            .xsmall()
            .label("Open the page of the provider")
            .on_click(move |_, _, cx| cx.open_url(page))
    });
    h_flex()
        .gap_2()
        .child(quiet(age, cx).text_xs())
        .child(again)
        .child(div().flex_1())
        .children(page)
}

/// How worried the user should be with this many percent left.
pub fn color(left: f64, cx: &App) -> Hsla {
    let theme = cx.theme();
    if left <= ALMOST_NOTHING {
        theme.danger
    } else if left <= LITTLE {
        theme.warning
    } else {
        theme.primary
    }
}
