//! Draws the list of the runs.

use std::ops::Range;

use gpui_kit::{
    component::{
        button::{Button, ButtonVariants as _},
        h_flex,
        input::Input,
        v_flex, ActiveTheme as _, Selectable as _, Sizable as _,
    },
    prelude::FluentBuilder as _,
    *,
};
use rusty_app::runs::{words, Ending, Run};

use crate::rows::{column, draw_line, draw_names, quiet, wide};

use super::RunsTab;

/// The columns whose width is fixed, in the size of the text.
const HOW: f32 = 10.;
const WHEN: f32 = 7.;
const TIME: f32 = 6.;
const NUMBER: f32 = 4.;

const ENDINGS: [(Option<Ending>, &str); 5] = [
    (None, "All"),
    (Some(Ending::Working), "Working"),
    (Some(Ending::Done), "Done"),
    (Some(Ending::Stopped), "Stopped"),
    (Some(Ending::Failed), "Failed"),
];

impl RunsTab {
    fn fitting(&self) -> impl Iterator<Item = &Run> {
        let runs = self.listed.runs.iter();
        runs.filter(|run| self.filter.fits(run))
    }

    pub(super) fn draw_list(&self, cx: &mut Context<Self>) -> Div {
        let count = self.fitting().count();
        let draw = cx.processor(|tab, places: Range<usize>, _, cx| {
            let runs = tab.fitting().skip(places.start).take(places.len());
            let lines = runs.map(|run| tab.draw_in_list(run, cx).into_any_element());
            lines.collect()
        });
        let is_wide = self.is_wide;
        let names = draw_names(cx)
            .child(wide().child("Message"))
            .child(column(HOW).child("How it ended"))
            .child(column(WHEN).child("When"))
            .child(column(TIME).child("Took"))
            .when(is_wide, |names| {
                names
                    .child(column(NUMBER).child("Tools"))
                    .child(column(NUMBER).child("Tokens"))
                    .child(column(HOW).child("Model"))
            });
        let nothing = if self.listed.runs.is_empty() {
            "The agent has not worked in this project yet."
        } else {
            "No run fits."
        };
        let nothing = (count == 0).then(|| quiet(nothing, cx).p_4().text_sm());
        v_flex()
            .size_full()
            .child(self.draw_filter(count, cx))
            .child(names)
            .children(nothing)
            .child(uniform_list("runs", count, draw).flex_1().min_h_0())
    }

    fn draw_filter(&self, count: usize, cx: &mut Context<Self>) -> Div {
        let endings = ENDINGS.map(|(ending, name)| {
            Button::new(SharedString::from(format!("only-{name}")))
                .ghost()
                .xsmall()
                .label(name)
                .selected(self.filter.ending == ending)
                .on_click(cx.listener(move |tab, _, _, cx| {
                    tab.filter.ending = ending;
                    cx.notify();
                }))
        });
        h_flex()
            .flex_none()
            .flex_wrap()
            .px_3()
            .py_2()
            .gap_3()
            .text_sm()
            .child(div().w(rems(14.)).child(Input::new(&self.text).small()))
            .child(h_flex().gap_1().children(endings))
            .child(quiet(words::count(count as u64, "run"), cx))
    }

    fn draw_in_list(&self, run: &Run, cx: &Context<Self>) -> impl IntoElement + use<> {
        let id = run.id;
        let took = run.took.map_or(String::new(), words::duration);
        let is_wide = self.is_wide;
        let name = format!("{}, {}", run.title, run.when);
        draw_line("run", &name, cx)
            .child(wide().child(run.title.clone()))
            .child(
                column(HOW)
                    .text_color(color_of(run.ending, cx))
                    .child(run.how),
            )
            .child(column(WHEN).child(quiet(run.when.clone(), cx)))
            .child(column(TIME).child(took))
            .when(is_wide, |line| {
                line.child(column(NUMBER).child(run.tool_calls.to_string()))
                    .child(column(NUMBER).child(words::tokens(run.used.total())))
                    .child(column(HOW).child(quiet(run.model.clone(), cx)))
            })
            .on_click(cx.listener(move |tab, _, _, cx| tab.open(Some(id), cx)))
    }
}

pub(super) fn color_of(ending: Ending, cx: &App) -> Hsla {
    let theme = cx.theme();
    match ending {
        Ending::Working => theme.info,
        Ending::Done => theme.success,
        Ending::Stopped => theme.warning,
        Ending::Failed => theme.danger,
    }
}
