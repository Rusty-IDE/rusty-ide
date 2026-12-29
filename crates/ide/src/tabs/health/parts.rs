//! What the lists and the selected file have in common.

use gpui_kit::{
    component::{h_flex, ActiveTheme as _},
    prelude::FluentBuilder,
    TestSupportExt as _, *,
};
use rusty_app::analysis::{Band, Severity};

/// Every line of a list has this height, so only those that are seen have to be drawn.
const LINE: Rems = rems(2.25);

pub fn color_of(band: Band, cx: &App) -> Hsla {
    let theme = cx.theme();
    match band {
        Band::Excellent => theme.success,
        Band::Good => theme.info,
        Band::Fair => theme.warning,
        Band::NeedsWork => theme.primary,
        Band::AtRisk => theme.danger,
    }
}

/// A score with what it means.
pub fn draw_score(score: Option<f64>, cx: &App) -> Div {
    let Some(score) = score else {
        return quiet("not measured", cx);
    };
    let band = Band::of(score);
    let text = format!("{score:.1} · {}", band.label());
    div().text_color(color_of(band, cx)).child(text)
}

/// Shows how bad something is.
pub fn draw_dot(severity: Severity, cx: &App) -> Div {
    let theme = cx.theme();
    let color = match severity {
        Severity::Critical | Severity::High => theme.danger,
        Severity::Medium => theme.warning,
        Severity::Low => theme.muted_foreground,
    };
    div().size_2().flex_none().rounded_full().bg(color)
}

pub fn quiet(text: impl Into<SharedString>, cx: &App) -> Div {
    let color = cx.theme().muted_foreground;
    div().text_color(color).child(text.into())
}

/// A line on which the user can click. `what` is the start of its id, and `name` what it is about.
pub fn draw_line(
    what: &str,
    name: &str,
    cx: &App,
) -> impl StatefulInteractiveElement + Styled + ParentElement + FluentBuilder + IntoElement + use<>
{
    let theme = cx.theme();
    let hover = theme.accent;
    let line = h_flex()
        .id(SharedString::from(format!("{what} {name}")))
        .test_support()
        .role(Role::Button)
        .aria_label(SharedString::from(name.to_owned()));
    line.w_full()
        .h(LINE)
        .px_3()
        .gap_4()
        .text_sm()
        .border_b_1()
        .border_color(theme.border)
        .cursor_pointer()
        .hover(move |line| line.bg(hover))
}

/// The names of the columns above the lines.
pub fn draw_names(cx: &App) -> Div {
    h_flex()
        .flex_none()
        .w_full()
        .px_3()
        .py_1()
        .gap_4()
        .text_xs()
        .text_color(cx.theme().muted_foreground)
        .border_b_1()
        .border_color(cx.theme().border)
}

/// The column that takes the space that is left.
pub fn wide() -> Div {
    div().flex_1().min_w_0().truncate()
}

/// A column that is so wide in every line.
pub fn column(width: f32) -> Div {
    div().w(rems(width)).flex_none().truncate()
}
