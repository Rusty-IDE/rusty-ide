//! How much of a subscription is used. It shows nothing when the provider does not tell.

use gpui_kit::{
    component::{alert::Alert, h_flex, progress::Progress, v_flex, ActiveTheme as _},
    *,
};
use rusty_app::models::{Limit, Provider, Usage, Who};

use crate::shared::{heading, Shared};

/// See the module.
pub struct UsagePart {
    shared: Shared,
    usage: Result<Option<Usage>, String>,
    /// The question to the provider. A new one ends the old one.
    asks: Task<()>,
}

impl UsagePart {
    pub fn new(shared: Shared) -> Self {
        Self {
            shared,
            usage: Ok(None),
            asks: Task::ready(()),
        }
    }

    pub fn clear(&mut self, cx: &mut Context<Self>) {
        self.usage = Ok(None);
        self.asks = Task::ready(());
        cx.notify();
    }

    /// Asks the provider, when somebody is signed in.
    pub fn ask(&mut self, provider: &Provider, who: &Who, cx: &mut Context<Self>) {
        if *who == Who::Nobody {
            self.clear(cx);
            return;
        }
        let (models, provider) = (self.shared.app.models.clone(), provider.clone());
        self.asks = cx.spawn(async move |part, cx| {
            let usage = models.usage(&provider).await;
            let shown = part.update(cx, |part, cx| {
                part.usage = usage;
                cx.notify();
            });
            // The tab may be closed already.
            drop(shown);
        });
    }
}

impl Render for UsagePart {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        match &self.usage {
            Ok(None) => div(),
            Ok(Some(usage)) => {
                let limits = usage.limits.iter().enumerate();
                let limits = limits.map(|(place, limit)| draw_limit(place, limit, cx));
                v_flex()
                    .gap_2()
                    .child(heading("Subscription", cx))
                    .children(usage.subscription.clone())
                    .children(limits)
            }
            Err(why) => {
                let why = format!("Your usage is not known: {why}");
                div().child(Alert::warning("usage-problem", why))
            }
        }
    }
}

fn draw_limit(place: usize, limit: &Limit, cx: &App) -> Div {
    let again = limit.starts_again.as_ref();
    let again = again.map(|day| format!("starts again {day}"));
    let used = limit.used_percent.map(|used| format!("{used:.0}% used"));
    let told: Vec<_> = used.into_iter().chain(again).collect();
    let bar = limit.used_percent.map(|used| {
        Progress::new(("used", place))
            .value(used.clamp(0., 100.) as f32)
            .accessibility_label(limit.label.clone())
    });
    v_flex()
        .gap_1()
        .text_sm()
        .child(
            h_flex().justify_between().child(limit.label.clone()).child(
                div()
                    .text_color(cx.theme().muted_foreground)
                    .child(told.join(", ")),
            ),
        )
        .children(bar)
}
