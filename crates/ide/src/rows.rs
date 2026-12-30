//! The lines of a list with columns, in every tab the same.

use gpui_kit::{
    component::{h_flex, v_flex, ActiveTheme as _},
    prelude::FluentBuilder,
    TestSupportExt as _, *,
};

/// Every line of a list has this height, so only those that are seen have to be drawn.
const LINE: Rems = rems(2.25);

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

/// A line of a menu, with what it means below it.
pub fn explained(title: SharedString, about: SharedString, cx: &App) -> Div {
    let about = quiet(about, cx).text_xs().whitespace_normal().line_clamp(2);
    v_flex().max_w(rems(26.)).py_1().child(title).child(about)
}
