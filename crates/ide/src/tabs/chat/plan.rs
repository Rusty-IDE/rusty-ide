//! Draws how far the work is: the steps of the workflow, and the tasks of the agent.

use gpui_kit::{
    component::{
        button::{Button, ButtonVariants as _},
        h_flex, v_flex, ActiveTheme as _, IconName, Sizable as _,
    },
    *,
};
use rusty_app::chats::{Line, LineState};

use crate::shared::heading;

use super::Chat;

impl Chat {
    /// Only while there is something in it.
    pub(super) fn draw_plan(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let work = self.conversation.work();
        let (workflow, tasks) = (work.workflow(), work.tasks());
        let steps = workflow.iter().flat_map(|workflow| &workflow.steps);
        let all: Vec<_> = steps.chain(&tasks).cloned().collect();
        let last = all.last()?;
        let now = all.iter().find(|line| line.state == LineState::Started);
        let now = &now.unwrap_or(last).text;
        let lists = self.plan_is_open.then(|| {
            let steps = workflow.map(|workflow| draw_list(workflow.title, &workflow.steps, cx));
            let tasks = (!tasks.is_empty()).then(|| draw_list("Tasks".into(), &tasks, cx));
            v_flex()
                .id("plan-lists")
                .max_h(rems(14.))
                .overflow_y_scroll()
                .gap_3()
                .pt_2()
                .children(steps)
                .children(tasks)
        });
        let top = self.draw_plan_top(how_far(&all), now, cx);
        Some(bar(cx).child(top).children(lists))
    }

    /// What is done now is only here while the lists are folded.
    fn draw_plan_top(&self, count: String, now: &str, cx: &mut Context<Self>) -> Div {
        let (icon, hint, now) = if self.plan_is_open {
            (IconName::ChevronDown, "Fold it", "")
        } else {
            (IconName::ChevronUp, "Show all", now)
        };
        let toggle = Button::new("toggle-plan")
            .ghost()
            .xsmall()
            .icon(icon)
            .tooltip(hint)
            .on_click(cx.listener(|chat, _, _, cx| {
                chat.plan_is_open = !chat.plan_is_open;
                cx.notify();
            }));
        let muted = cx.theme().muted_foreground;
        let now = div().flex_1().min_w_0().truncate().child(now.to_owned());
        h_flex()
            .gap_2()
            .text_sm()
            .child("Plan")
            .child(div().text_color(muted).child(count))
            .child(now.text_color(muted))
            .child(toggle)
    }
}

/// The frame around what is above the message field.
pub fn bar(cx: &App) -> Div {
    v_flex()
        .w_full()
        .px_3()
        .py_2()
        .bg(cx.theme().sidebar)
        .border_1()
        .border_color(cx.theme().border)
        .rounded(cx.theme().radius_lg)
}

/// Such as "2 of 5".
fn how_far(lines: &[Line]) -> String {
    let is_over = |line: &&Line| matches!(line.state, LineState::Done | LineState::LeftOut);
    let over = lines.iter().filter(is_over).count();
    format!("{over} of {}", lines.len())
}

fn draw_list(title: String, lines: &[Line], cx: &App) -> Div {
    let lines = lines.iter().map(|line| draw_line(line, cx));
    v_flex().gap_1().child(heading(title, cx)).children(lines)
}

fn draw_line(line: &Line, cx: &App) -> Div {
    let theme = cx.theme();
    let muted = theme.muted_foreground;
    let (icon, color) = match line.state {
        LineState::Open => ("○", muted),
        LineState::Started => ("●", theme.primary),
        LineState::Done => ("✓", theme.success),
        LineState::Waits => ("?", theme.warning),
        LineState::LeftOut => ("–", muted),
    };
    let text = if line.state == LineState::Started {
        theme.foreground
    } else {
        muted
    };
    h_flex()
        .items_start()
        .gap_2()
        .text_sm()
        .child(
            div()
                .w_4()
                .flex_none()
                .text_center()
                .text_color(color)
                .child(icon),
        )
        .child(div().min_w_0().text_color(text).child(line.text.clone()))
        .child(
            div()
                .flex_none()
                .text_xs()
                .text_color(muted)
                .child(line.note),
        )
}
