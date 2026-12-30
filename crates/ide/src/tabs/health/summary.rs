//! Draws how good all of the code is.

use gpui_kit::{
    component::{
        button::{Button, ButtonVariants as _},
        h_flex, v_flex, ActiveTheme as _, Selectable as _, Sizable as _,
    },
    *,
};
use rusty_app::analysis::Health;

use super::{
    parts::{color_of, draw_score, quiet},
    HealthTab,
};

const HOW: &str = "Every file starts at 10 and loses points for what is found: long, nested or copied code, missing tests, a \
                   restless history, and in files such as Terraform and pipelines what is unsafe or left open. A large file counts more than a small one.";

impl HealthTab {
    pub(super) fn draw_summary(&self, health: &Health, cx: &mut Context<Self>) -> impl IntoElement {
        let without_history = health.analysis().without_history.as_ref();
        let without_history = without_history
            .map(|why| quiet(format!("The history of Git is not part of it: {why}"), cx));
        let without_rules = health.analysis().without_rules.as_ref();
        let without_rules = without_rules.map(|why| {
            quiet(
                format!("The rules in .rusty/guidelines are not used: {why}"),
                cx,
            )
        });
        v_flex()
            .flex_none()
            .px_6()
            .pb_4()
            .gap_3()
            .child(self.draw_numbers(health, cx))
            .child(quiet(HOW, cx).text_xs())
            .children(without_history.map(Styled::text_xs))
            .children(without_rules.map(Styled::text_xs))
            .child(Self::draw_bar(health, cx))
            .child(self.draw_bands(health, cx))
    }

    fn draw_numbers(&self, health: &Health, cx: &mut Context<Self>) -> impl IntoElement {
        let numbers = &health.numbers;
        let issues: usize = health.kinds.iter().map(|kind| kind.issues).sum();
        let worst = numbers.worst_file.as_ref().map(|worst| {
            let path = worst.path.clone();
            Button::new("worst-file")
                .ghost()
                .small()
                .label(format!("Worst file: {:.1}", worst.score))
                .tooltip(path.clone())
                .on_click(cx.listener(move |tab, _, _, cx| tab.select(Some(path.clone()), cx)))
        });
        let easy = numbers
            .maintainability_average
            .map(|score| draw_number(format!("{score:.1}"), "easy to change", cx));
        let hotspots = numbers.hotspot_health.map(|health| {
            let about = "in the files that change most";
            draw_number(format!("{health:.1}"), about, cx)
        });
        h_flex()
            .flex_wrap()
            .gap_x_8()
            .gap_y_3()
            .child(draw_score(numbers.average, cx).text_2xl())
            .children(easy)
            .children(hotspots)
            .child(draw_number(issues.to_string(), "issues", cx))
            .children(worst)
    }

    /// How much of the code is how good.
    fn draw_bar(health: &Health, cx: &App) -> impl IntoElement {
        let shares = health.numbers.distribution.iter().map(|share| {
            let part = f64::from(share.nloc_per_mille) / 1000.;
            div()
                .h_full()
                .w(relative(part as f32))
                .bg(color_of(share.band, cx))
        });
        h_flex()
            .h_2()
            .w_full()
            .overflow_hidden()
            .rounded_full()
            .bg(cx.theme().muted)
            .children(shares)
    }

    /// Says what the bar shows. A click shows only these files.
    fn draw_bands(&self, health: &Health, cx: &mut Context<Self>) -> impl IntoElement {
        let shares = health.numbers.distribution.iter().map(|share| {
            let band = share.band;
            let is_picked = self.filter.band == Some(band);
            let part = share.nloc_per_mille as f32 / 10.;
            let label = h_flex()
                .gap_1()
                .child(div().size_2().rounded_full().bg(color_of(band, cx)))
                .child(format!(
                    "{}: {} files, {part:.0}%",
                    band.label(),
                    share.files
                ));
            let pick = cx.listener(move |tab, _, _, cx| {
                tab.show_only(|filter| filter.band = (!is_picked).then_some(band), cx);
            });
            Button::new(band.label())
                .ghost()
                .xsmall()
                .selected(is_picked)
                .tooltip("Show only these files")
                .child(label)
                .on_click(pick)
        });
        h_flex().flex_wrap().gap_2().children(shares)
    }
}

fn draw_number(number: String, about: impl Into<SharedString>, cx: &App) -> impl IntoElement {
    h_flex()
        .items_baseline()
        .gap_2()
        .child(div().text_lg().child(number))
        .child(quiet(about, cx).text_sm())
}
