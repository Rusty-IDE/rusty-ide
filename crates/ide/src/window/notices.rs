//! Draws what went wrong.

use gpui_kit::{
    component::{
        button::{Button, ButtonVariants as _},
        h_flex, v_flex, ActiveTheme as _, Icon, IconName, Sizable as _,
    },
    *,
};
use rusty_app::processes::State;

use super::MainWindow;

impl MainWindow {
    /// A new version and what went wrong, above the page.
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
        let processes = self.processes.read(cx).clone().into_iter();
        let failed = processes.filter_map(|one| match one.state {
            State::Failed(why) if !self.put_away.contains(&one.name) => {
                Some(Self::draw_failed(&one.name, &why, cx))
            }
            _ => None,
        });
        let failed: Vec<_> = failed.collect();
        v_flex()
            .flex_none()
            .w_full()
            .children(self.draw_update(cx))
            .children(problems)
            .children(failed)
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

    /// A process that did not work, and can be tried again.
    fn draw_failed(name: &str, why: &str, cx: &mut Context<Self>) -> Div {
        let (again, put_away) = (name.to_owned(), name.to_owned());
        let again = cx.listener(move |main, _, _, _| {
            main.put_away.remove(&again);
            main.shared.app.processes.again(&again);
        });
        let put_away = cx.listener(move |main, _, _, cx| {
            main.put_away.insert(put_away.clone());
            cx.notify();
        });
        let id = |what: &str| SharedString::from(format!("{what}-{name}"));
        line(format!("{name}: {why}"), cx)
            .child(
                Button::new(id("again"))
                    .xsmall()
                    .label("Try again")
                    .on_click(again),
            )
            .child(close(id("put-away")).on_click(put_away))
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
