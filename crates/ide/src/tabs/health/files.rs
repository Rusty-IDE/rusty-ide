//! Draws the list of the files, and what it leaves out.

use std::ops::Range;

use gpui_kit::{
    component::{
        button::Button, checkbox::Checkbox, h_flex, input::Input, v_flex, ActiveTheme as _,
        IconName, Sizable as _,
    },
    prelude::FluentBuilder as _,
    *,
};
use rusty_app::analysis::{name_of_kind, AnalysedFile, Filter, Health};

use super::{
    parts::{column, draw_dot, draw_line, draw_names, draw_score, quiet, wide},
    HealthTab,
};

/// The columns whose width is fixed, in the size of the text.
const HEALTH: f32 = 9.;
const NUMBER: f32 = 4.;

impl HealthTab {
    pub(super) fn draw_files(&self, health: &Health, cx: &mut Context<Self>) -> Div {
        let count = health.files(&self.filter).len();
        let draw = cx.processor(|tab, places: Range<usize>, _, cx| {
            let files = tab.health.iter();
            let files = files.flat_map(|health| health.files(&tab.filter));
            let files = files.skip(places.start).take(places.len());
            let lines = files.map(|file| tab.draw_file(file, cx).into_any_element());
            lines.collect()
        });
        let is_wide = self.selected.is_none();
        let names = draw_names(cx)
            .child(wide().child("File"))
            .child(column(HEALTH).child("Health"))
            .child(column(NUMBER).child("Lines"))
            .child(column(NUMBER).child("Issues"))
            .when(is_wide, |names| names.child(wide().child("Largest issue")));
        let nothing = (count == 0).then(|| quiet("No file fits.", cx).p_4().text_sm());
        v_flex()
            .size_full()
            .child(self.draw_filter(format!("{count} files, the worst first"), cx))
            .child(names)
            .children(nothing)
            .child(uniform_list("health-files", count, draw).flex_1().min_h_0())
    }

    /// `about` tells what is shown.
    pub(super) fn draw_filter(&self, about: String, cx: &mut Context<Self>) -> Div {
        let tests = cx.listener(|tab, hidden: &bool, _, cx| {
            tab.filter.without_tests = *hidden;
            cx.notify();
        });
        let tests = Checkbox::new("without-tests")
            .label("Without tests")
            .checked(self.filter.without_tests)
            .on_change(tests);
        let infrastructure = self.draw_only_infrastructure(cx);
        h_flex()
            .flex_none()
            .flex_wrap()
            .px_3()
            .py_2()
            .gap_3()
            .text_sm()
            .child(div().w(rems(14.)).child(Input::new(&self.text).small()))
            .child(tests)
            .children(infrastructure)
            .children(self.draw_picked(cx))
            .child(quiet(about, cx))
    }

    /// `None` when there is no such file.
    fn draw_only_infrastructure(&self, cx: &mut Context<Self>) -> Option<Checkbox> {
        let is_there = self.health.as_ref()?.has_infrastructure();
        let only = cx.listener(|tab, only: &bool, _, cx| {
            tab.filter.only_infrastructure = *only;
            cx.notify();
        });
        is_there.then(|| {
            Checkbox::new("only-infrastructure")
                .label("Only infrastructure")
                .checked(self.filter.only_infrastructure)
                .on_change(only)
        })
    }

    /// What the user picked in another list, with a click to take it away.
    fn draw_picked(&self, cx: &mut Context<Self>) -> Vec<Button> {
        let button = |label: String, take_away: fn(&mut Filter)| {
            Button::new(SharedString::from(format!("not-only-{label}")))
                .outline()
                .xsmall()
                .icon(IconName::Close)
                .label(label)
                .tooltip("Show the others, too")
                .on_click(cx.listener(move |tab, _, _, cx| {
                    take_away(&mut tab.filter);
                    cx.notify();
                }))
        };
        let Filter {
            kind, folder, band, ..
        } = &self.filter;
        let kind = kind.map(|kind| button(name_of_kind(kind), |filter| filter.kind = None));
        let folder = folder.clone();
        let folder = folder.map(|folder| button(folder, |filter| filter.folder = None));
        let band = band.map(|band| button(band.label().into(), |filter| filter.band = None));
        [kind, folder, band].into_iter().flatten().collect()
    }

    fn draw_file(&self, file: &AnalysedFile, cx: &Context<Self>) -> impl IntoElement + use<> {
        let is_selected = self.selected.as_deref() == Some(&*file.path);
        let issues = file.issues();
        let count = issues.first().map(|worst| {
            h_flex()
                .gap_2()
                .child(draw_dot(worst.severity(), cx))
                .child(issues.len().to_string())
        });
        let path = file.path.clone();
        let line = draw_line("file", &path, cx)
            .aria_selected(is_selected)
            .when(is_selected, |line| line.bg(cx.theme().sidebar_accent))
            .child(draw_path(file, cx))
            .child(column(HEALTH).child(draw_score(file.health(), cx)))
            .child(column(NUMBER).child(file.lines().to_string()))
            .child(column(NUMBER).children(count))
            .when(self.selected.is_none(), |line| {
                let largest = issues.first().map(|worst| worst.reason().to_owned());
                line.child(wide().children(largest.map(|why| quiet(why, cx).truncate())))
            });
        line.on_click(cx.listener(move |tab, _, _, cx| tab.select(Some(path.clone()), cx)))
    }
}

/// The name comes first, because a long path is cut off at its end.
fn draw_path(file: &AnalysedFile, cx: &App) -> Div {
    let (folder, name) = file.path.rsplit_once('/').unwrap_or(("", &file.path));
    let facts = [(file.is_hotspot(), "changes often"), (file.is_test, "test")];
    let facts = facts.into_iter().filter(|(is_so, _)| *is_so);
    let facts = facts.map(|(_, fact)| fact).chain(file.technology());
    let facts = facts.map(|fact| quiet(fact, cx).flex_none().text_xs());
    h_flex()
        .flex_1()
        .min_w_0()
        .gap_2()
        .child(div().flex_none().child(name.to_owned()))
        .children(facts)
        .child(quiet(folder.to_owned(), cx).min_w_0().truncate().text_xs())
}
