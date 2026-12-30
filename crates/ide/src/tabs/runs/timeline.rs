//! Draws the steps of a run, each with a bar that shows when it worked.

use std::{ops::Range, time::Duration};

use gpui_kit::{
    component::{
        button::{Button, ButtonVariants as _},
        h_flex, v_flex, ActiveTheme as _, IconName, Sizable as _,
    },
    prelude::FluentBuilder as _,
    *,
};
use rusty_app::runs::{words, How, Kind, Run, Step};

use crate::{
    rows::{column, draw_line, quiet, wide},
    sidebar::OpenTab,
    tabs::What,
};

use super::{list::color_of, RunsTab};

/// The columns whose width is fixed, in the size of the text.
const NAME: f32 = 11.;
const TIME: f32 = 5.5;

/// How far the steps of a helper are moved to the right.
const INSIDE: f32 = 1.25;

/// A short step is still seen.
const SHORTEST: Pixels = px(3.);

impl RunsTab {
    pub(super) fn draw_run(&self, run: &Run, cx: &mut Context<Self>) -> Div {
        let draw = cx.processor(|tab, places: Range<usize>, _, cx| {
            let steps = tab.timeline.steps.iter();
            let steps = steps.skip(places.start).take(places.len());
            let lines = steps.map(|step| tab.draw_step(step, cx).into_any_element());
            lines.collect()
        });
        let count = self.timeline.steps.len();
        let steps = uniform_list("run-steps", count, draw).size_full();
        let details = self.selected().map(|step| self.draw_details(step, cx));
        let body = if self.is_wide { h_flex() } else { v_flex() };
        v_flex().size_full().child(Self::draw_head(run, cx)).child(
            body.flex_1()
                .min_h_0()
                .w_full()
                .items_stretch()
                .border_t_1()
                .border_color(cx.theme().border)
                .child(div().flex_1().min_w_0().min_h_0().child(steps))
                .children(details),
        )
    }

    /// What the run was about, and its numbers.
    fn draw_head(run: &Run, cx: &mut Context<Self>) -> impl IntoElement {
        let chat = run.chat;
        let back = Button::new("all-runs")
            .ghost()
            .small()
            .icon(IconName::ArrowLeft)
            .tooltip("All runs")
            .on_click(cx.listener(|tab, _, _, cx| tab.open(None, cx)));
        let to_chat = Button::new("open-chat")
            .outline()
            .small()
            .label("Open chat")
            .on_click(cx.listener(move |_, _, _, cx| cx.emit(OpenTab(What::Chat(chat)))));
        let title = h_flex()
            .gap_2()
            .child(back)
            .child(
                wide()
                    .font_weight(FontWeight::BOLD)
                    .child(run.title.clone()),
            )
            .child(to_chat);
        v_flex()
            .flex_none()
            .px_3()
            .py_2()
            .gap_1()
            .child(title)
            .child(draw_facts(run, cx))
    }

    fn draw_step(&self, step: &Step, cx: &Context<Self>) -> impl IntoElement + use<> {
        let id = step.id;
        let is_selected = self.selected == Some(id);
        let picked = cx.theme().accent;
        let color = color_of_step(step, cx);
        let took = match (step.took, step.how) {
            (Some(Duration::ZERO), _) => String::new(),
            (Some(took), _) => words::duration(took),
            (None, _) => "works…".into(),
        };
        let name = h_flex()
            .gap_2()
            .pl(rems(INSIDE * step.depth as f32))
            .child(div().size_2().flex_none().rounded_full().bg(color))
            .child(wide().child(step.name.clone()));
        let is_wrong = step.how == How::Failed;
        let about = quiet(step.about.clone(), cx).truncate();
        let about = about.when(is_wrong, |about| about.text_color(cx.theme().danger));
        let line = format!("{} {}", id.1, step.name);
        draw_line("step", &line, cx)
            .when(is_selected, |line| line.bg(picked))
            .child(column(NAME).child(name))
            .child(wide().child(about))
            .child(self.draw_bar(step, color))
            .child(column(TIME).text_right().child(took))
            .on_click(cx.listener(move |tab, _, _, cx| {
                let is_open = tab.selected == Some(id);
                tab.select((!is_open).then_some(id), cx);
            }))
    }

    /// The whole width is the whole run.
    fn draw_bar(&self, step: &Step, color: Hsla) -> Div {
        let whole = self.timeline.length.as_secs_f32().max(0.001);
        let part = |time: Duration| (time.as_secs_f32() / whole).clamp(0., 1.);
        let from = part(step.from);
        let length = step.took.map_or(1. - from, part);
        let bar = div()
            .absolute()
            .top_0()
            .h_full()
            .left(relative(from.min(0.99)))
            .w(relative(length.min(1. - from)))
            .min_w(SHORTEST)
            .rounded_xs()
            .bg(color);
        let width = if self.is_wide {
            relative(0.3)
        } else {
            relative(0.2)
        };
        div().relative().flex_none().h_2().w(width).child(bar)
    }
}

/// Its ending and its numbers.
fn draw_facts(run: &Run, cx: &App) -> Div {
    let helpers = (run.helpers > 0).then(|| words::count(run.helpers, "helper"));
    let cost = (run.used.cost > 0).then(|| words::cost(run.used.cost));
    let facts = [
        Some(run.when.clone()),
        run.took.map(words::duration),
        Some(words::count(run.tool_calls, "tool call")),
        helpers,
        Some(format!("{} tokens", words::tokens(run.used.total()))),
        cost,
        Some(run.model.clone()),
    ];
    let facts = facts.into_iter().flatten().map(|fact| quiet(fact, cx));
    h_flex()
        .flex_wrap()
        .gap_x_4()
        .text_sm()
        .child(div().text_color(color_of(run.ending, cx)).child(run.how))
        .children(facts)
}

fn color_of_step(step: &Step, cx: &App) -> Hsla {
    let theme = cx.theme();
    match (step.how, step.kind) {
        (How::Failed, _) => theme.danger,
        (How::Stopped, _) => theme.muted_foreground,
        (_, Kind::Model) => theme.primary,
        (_, Kind::Tool) => theme.info,
        (_, Kind::Approval | Kind::Pause) => theme.warning,
        (_, Kind::Check | Kind::Job) => theme.success,
        (_, Kind::Helper) => theme.chart_5,
        (_, Kind::Note) => theme.muted_foreground,
    }
}
