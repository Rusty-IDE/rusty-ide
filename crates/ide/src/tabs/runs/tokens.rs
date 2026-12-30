//! Draws what the models used over time.

use gpui_kit::{
    component::{
        button::{Button, ButtonVariants as _},
        chart::BarChart,
        date_picker::DatePicker,
        h_flex, v_flex, ActiveTheme as _, Selectable as _, Sizable as _,
    },
    *,
};
use rusty_app::runs::{token_use, words, Day, ModelUse, Period, TokenUse, Used};

use crate::rows::{column, draw_names, quiet, wide};

use super::RunsTab;

/// The columns with numbers, in the size of the text.
const NUMBER: f32 = 5.;

const PERIODS: [(Period, &str); 5] = [
    (Period::Today, "Today"),
    (Period::Yesterday, "Yesterday"),
    (Period::Last(7), "7 days"),
    (Period::Last(30), "30 days"),
    (Period::All, "All time"),
];

/// With more days than this, not every one has its name.
const NAMES: usize = 10;

impl RunsTab {
    pub(super) fn draw_tokens(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let found = token_use(&self.listed.uses, self.period);
        let nothing = found.models.is_empty();
        let nothing = nothing.then(|| quiet("No model was asked in these days.", cx).text_sm());
        // One day alone says nothing about time.
        let days = (nothing.is_none() && found.days.len() > 1).then(|| draw_days(&found, cx));
        let models = nothing
            .is_none()
            .then(|| self.draw_models(&found.models, cx));
        v_flex()
            .id("tokens")
            .size_full()
            .overflow_y_scroll()
            .p_3()
            .gap_4()
            .child(self.draw_periods(cx))
            .child(draw_total(&found.total, cx))
            .children(nothing)
            .children(days)
            .children(models)
    }

    fn draw_periods(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let periods = PERIODS.map(|(period, name)| {
            Button::new(SharedString::from(format!("period-{name}")))
                .ghost()
                .xsmall()
                .label(name)
                .selected(self.period == period)
                .on_click(cx.listener(move |tab, _, window, cx| {
                    tab.use_period(period, window, cx);
                }))
        });
        let dates = DatePicker::new(&self.dates)
            .small()
            .placeholder("From – to");
        h_flex()
            .flex_wrap()
            .gap_3()
            .child(h_flex().gap_1().children(periods))
            .child(div().w(rems(16.)).child(dates))
    }

    fn draw_models(&self, models: &[ModelUse], cx: &App) -> Div {
        let numbers = |one: &Used| {
            [
                words::tokens(one.new_input()),
                words::tokens(one.cached),
                words::tokens(one.output),
                cost_of(one),
            ]
        };
        let names = ["Runs", "New", "Cached", "Output", "Cost"];
        let names = draw_names(cx)
            .child(wide().child("Model"))
            .children(names.map(|name| column(NUMBER).child(name)));
        let lines = models.iter().map(|one| {
            h_flex()
                .w_full()
                .px_3()
                .py_2()
                .gap_4()
                .text_sm()
                .border_b_1()
                .border_color(cx.theme().border)
                .child(wide().child(one.model.clone()))
                .child(column(NUMBER).child(one.runs.to_string()))
                .children(numbers(&one.used).map(|number| column(NUMBER).child(number)))
        });
        v_flex().w_full().child(names).children(lines)
    }
}

fn draw_total(total: &Used, cx: &App) -> impl IntoElement {
    let numbers = [
        ("tokens", words::tokens(total.total())),
        ("new input", words::tokens(total.new_input())),
        ("from the cache", words::tokens(total.cached)),
        ("output", words::tokens(total.output)),
        ("cost", cost_of(total)),
    ];
    let numbers = numbers.map(|(about, number)| {
        v_flex()
            .child(div().text_xl().child(number))
            .child(quiet(about, cx).text_xs())
    });
    h_flex().flex_wrap().gap_x_8().gap_y_3().children(numbers)
}

/// Most subscriptions do not say what a call costs.
fn cost_of(used: &Used) -> String {
    match used.cost {
        0 => "—".into(),
        cost => words::cost(cost),
    }
}

fn draw_days(found: &TokenUse, cx: &App) -> Div {
    let color = cx.theme().primary;
    let bars = BarChart::new(found.days.clone())
        .id("tokens-by-day")
        .accessibility_label("Tokens per day")
        .name("Tokens")
        .band(|day: &Day| day.name.clone())
        .value(|day: &Day| day.used.total() as f64)
        .fill(move |_, _, _, _| color)
        .value_axis(true)
        .value_tick_format(|count| words::tokens(count as u64))
        .tooltip_value(|_, count| words::tokens(count as u64).into())
        .band_tick_count(found.days.len().min(NAMES));
    div().w_full().h(rems(14.)).child(bars)
}
