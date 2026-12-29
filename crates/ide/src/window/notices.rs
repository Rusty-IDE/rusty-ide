//! Draws what went wrong, and how far the startup is.

use gpui_kit::{
    component::{
        button::{Button, ButtonVariants as _},
        h_flex,
        spinner::Spinner,
        v_flex, ActiveTheme as _, Icon, IconName, Sizable as _,
    },
    *,
};
use rusty_app::startup::State;

use super::MainWindow;

impl MainWindow {
    /// What went wrong, above the page.
    pub(super) fn draw_notices(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let problems = self
            .shared
            .problems
            .read(cx)
            .clone()
            .into_iter()
            .enumerate();
        let problems: Vec<_> = problems
            .map(|(place, problem)| Self::draw_problem(place, problem, cx))
            .collect();
        let steps = self.startup.read(cx).clone().into_iter();
        let steps = steps.filter_map(|one| match one.state {
            State::Failed(why) if !self.put_away.contains(one.step) => {
                Some(Self::draw_failed(one.step, &why, cx))
            }
            _ => None,
        });
        let steps: Vec<_> = steps.collect();
        v_flex()
            .flex_none()
            .w_full()
            .children(problems)
            .children(steps)
    }

    fn draw_problem(place: usize, problem: String, cx: &mut Context<Self>) -> Div {
        let put_away = cx.listener(move |main, _, _, cx| {
            main.shared.problems.update(cx, |all, cx| {
                all.remove(place);
                cx.notify();
            });
        });
        line(problem, cx).child(close(("problem", place)).on_click(put_away))
    }

    /// A step of the startup that did not work, and can be tried again.
    fn draw_failed(step: &'static str, why: &str, cx: &mut Context<Self>) -> Div {
        let again = cx.listener(|main, _, _, _| {
            main.put_away.clear();
            main.shared.app.startup.run();
        });
        let put_away = cx.listener(move |main, _, _, cx| {
            main.put_away.insert(step);
            cx.notify();
        });
        let button = Button::new(SharedString::from(format!("again-{step}")))
            .xsmall()
            .label("Try again");
        line(format!("{step}: {why}"), cx)
            .child(button.on_click(again))
            .child(close(SharedString::from(format!("put-away-{step}"))).on_click(put_away))
    }

    /// What the startup is doing, for the bar at the bottom.
    pub(super) fn draw_progress(&self, cx: &App) -> AnyElement {
        let steps = self.startup.read(cx).iter();
        let working = steps.filter(|one| matches!(one.state, State::Waiting | State::Working));
        let working: Vec<_> = working.map(|one| one.step).collect();
        if working.is_empty() {
            return "Ready".into_any_element();
        }
        h_flex()
            .gap_2()
            .child(Spinner::new().xsmall())
            .child(format!("Checking: {}", working.join(", ")))
            .into_any_element()
    }
}

fn line(text: String, cx: &App) -> Div {
    let warning = cx.theme().warning;
    h_flex()
        .w_full()
        .gap_2()
        .px_3()
        .py_1()
        .text_sm()
        .bg(warning.opacity(0.1))
        .border_b_1()
        .border_color(warning.opacity(0.35))
        .child(
            Icon::new(IconName::TriangleAlert)
                .small()
                .text_color(warning),
        )
        .child(div().flex_1().min_w_0().child(text))
}

fn close(id: impl Into<ElementId>) -> Button {
    Button::new(id)
        .ghost()
        .xsmall()
        .icon(IconName::Close)
        .tooltip("Put away")
}
