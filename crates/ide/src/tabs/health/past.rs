//! Draws how the score changed over time, and which files got better or worse.

use std::sync::Arc;

use gpui_kit::{
    component::{
        button::Button,
        chart::LineChart,
        h_flex,
        menu::{DropdownMenu as _, PopupMenu, PopupMenuItem},
        v_flex, ActiveTheme as _, Sizable as _,
    },
    *,
};
use rusty_app::{
    analysis::{FileMove, Past, PastScore, PAST},
    processes::State,
};

use super::{
    parts::{column, draw_line, draw_score, quiet, wide},
    HealthTab,
};

/// There is at least so much space below the lowest score.
const BELOW: f64 = 0.3;

const BEST: f64 = 10.;

/// A point of the line.
struct Point {
    label: Label,
    score: f64,
}

/// Two commits of the same day are two places on the line.
#[derive(Clone, PartialEq)]
struct Label {
    place: usize,
    text: SharedString,
}

impl From<Label> for SharedString {
    fn from(label: Label) -> Self {
        label.text
    }
}

impl HealthTab {
    pub(super) fn draw_past(&self, cx: &mut Context<Self>) -> Div {
        let past = self.repository.as_ref();
        let past = past.and_then(|one| self.pasts.read(cx).get(one)).cloned();
        let past = past.unwrap_or_default();
        let points = points(&past);
        // With the score of now alone there is no line.
        let line = (points.len() > 1).then(|| draw_time(points, cx));
        let body = div()
            .id("health-past")
            .size_full()
            .overflow_y_scroll()
            .child(
                v_flex()
                    .p_3()
                    .gap_4()
                    .child(self.draw_how_far(cx))
                    .children(line)
                    .children(self.draw_since(&past, cx)),
            );
        div().size_full().child(body)
    }

    /// What the line is about, or why there is none yet.
    fn draw_how_far(&self, cx: &App) -> Div {
        let text = match self.process(PAST, cx).map(|one| (&one.state, &one.how_far)) {
            Some((State::Failed(why), _)) => format!("The past is not known: {why}"),
            Some((State::Stopped, _)) => "This was stopped. Open it again to go on.".into(),
            Some((State::Working, far)) if !far.is_empty() => {
                format!("Looking at the past: {far}…")
            }
            Some((State::Working, _)) => "Looking at the past…".into(),
            _ => "How easy the code was to change, at commits of the current branch.".into(),
        };
        quiet(text, cx).text_sm()
    }

    fn draw_since(&self, past: &Past, cx: &Context<Self>) -> Option<Div> {
        let picked = self.since.as_ref();
        let picked = picked.and_then(|id| past.commits.iter().find(|one| one.commit == *id));
        let then = picked.or_else(|| past.usual())?;
        let since = then.scores.since(&past.now);
        let pick = h_flex()
            .gap_2()
            .text_sm()
            .child("What changed since")
            .child(draw_commits(past, then, cx));
        let nothing = since.worse.is_empty() && since.better.is_empty();
        let nothing = nothing.then(|| quiet("No file got much better or worse.", cx).text_sm());
        let since = v_flex()
            .gap_3()
            .child(pick)
            .children(nothing)
            .children(draw_moves("Worse", &since.worse, cx))
            .children(draw_moves("Better", &since.better, cx));
        Some(since)
    }
}

fn points(past: &Past) -> Vec<Point> {
    let commits = past.commits.iter();
    let commits = commits.filter_map(|one| Some((one.day.clone(), one.scores.all?)));
    let now = past.now.all;
    let all = commits.chain(now.map(|now| ("Now".into(), now)));
    let point = |(place, (day, score)): (usize, (String, f64))| Point {
        label: Label {
            place,
            text: day.into(),
        },
        score,
    };
    all.enumerate().map(point).collect()
}

fn draw_time(points: Vec<Point>, cx: &App) -> Div {
    let lowest = points.iter().map(|one| one.score).fold(BEST, f64::min);
    let line = LineChart::new(points)
        .id("health-line")
        .accessibility_label("How easy the code was to change over time")
        .name("Easy to change")
        .x(|one: &Point| one.label.clone())
        .y(|one: &Point| one.score)
        .y_domain((lowest - BELOW).floor().max(1.), BEST)
        .y_padding(0., 0.)
        .y_axis(true)
        .y_tick_format(|score| format!("{score:.1}"))
        .tooltip_value(|_, score| format!("{score:.2}").into())
        .stroke(cx.theme().primary)
        .linear()
        .dot()
        .x_tick_count(6);
    div().w_full().h(rems(13.)).child(line)
}

/// Picks the commit to compare with.
fn draw_commits(past: &Past, then: &PastScore, cx: &Context<HealthTab>) -> impl IntoElement {
    let commits: Vec<Arc<PastScore>> = past.commits.iter().rev().cloned().collect();
    let (picked, tab) = (then.commit.clone(), cx.entity());
    Button::new("health-since")
        .outline()
        .xsmall()
        .label(name_of(then))
        .dropdown_caret(true)
        .dropdown_menu(move |menu, _, _| {
            let menu = menu.max_h(px(420.)).scrollable(true);
            let lines = commits
                .iter()
                .filter(|one| one.scores.all.is_some())
                .map(|one| {
                    let (id, tab) = (one.commit.clone(), tab.clone());
                    PopupMenuItem::new(name_of(one))
                        .checked(id == picked)
                        .on_click(move |_, _, cx| {
                            tab.update(cx, |tab, cx| {
                                tab.since = Some(id.clone());
                                cx.notify();
                            });
                        })
                });
            lines.fold(menu, PopupMenu::item)
        })
}

fn name_of(commit: &PastScore) -> String {
    let short = commit.commit.get(..8).unwrap_or(&commit.commit);
    format!("{} · {short}", commit.day)
}

fn draw_moves(title: &'static str, files: &[FileMove], cx: &Context<HealthTab>) -> Option<Div> {
    if files.is_empty() {
        return None;
    }
    let lines = files.iter().map(|file| {
        let path = file.path.clone();
        draw_line("moved", &path, cx)
            .child(wide().child(path.clone()))
            .child(column(4.).child(quiet(format!("{:.1} →", file.from), cx)))
            .child(column(9.).child(draw_score(Some(file.to), cx)))
            .on_click(cx.listener(move |tab, _, _, cx| tab.select(Some(path.clone()), cx)))
    });
    let title = div().text_sm().font_weight(FontWeight::BOLD).child(title);
    Some(v_flex().gap_1().child(title).children(lines))
}
