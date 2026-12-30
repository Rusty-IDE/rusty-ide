//! Draws the selected file: what is wrong with it, what helps, and its functions.

use gpui_kit::{
    component::{
        button::{Button, ButtonVariants as _},
        h_flex, v_flex, ActiveTheme as _, IconName, Sizable as _,
    },
    *,
};
use rusty_app::analysis::{AnalysedFile, Issue};

use crate::shared::heading;

use super::{
    parts::{column, draw_dot, draw_line, draw_score, quiet, wide},
    HealthTab,
};

/// So many functions are shown.
const FUNCTIONS: usize = 10;

impl HealthTab {
    pub(super) fn draw_details(
        &self,
        file: &AnalysedFile,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let issues = file.issues();
        let nothing = issues.is_empty();
        let nothing = nothing.then(|| quiet("Nothing was found in this file.", cx).text_sm());
        let issues: Vec<_> = issues.iter().map(|issue| draw_issue(issue, cx)).collect();
        v_flex()
            .id("health-details")
            .w(relative(0.42))
            .flex_none()
            .h_full()
            .overflow_y_scroll()
            .p_4()
            .gap_4()
            .border_l_1()
            .border_color(cx.theme().border)
            .child(Self::draw_head(file, cx))
            .children(nothing)
            .children(issues)
            .children(draw_functions(file, cx))
    }

    fn draw_head(file: &AnalysedFile, cx: &mut Context<Self>) -> impl IntoElement {
        let close = Button::new("close-details")
            .ghost()
            .xsmall()
            .icon(IconName::Close)
            .tooltip("Close")
            .on_click(cx.listener(|tab, _, _, cx| tab.select(None, cx)));
        let improve = (!file.findings.is_empty()).then(|| {
            Button::new("improve-file")
                .primary()
                .small()
                .icon(IconName::Bot)
                .label("Improve with the agent")
                .tooltip("Writes a message for a new chat. You send it")
                .on_click(cx.listener(|tab, _, _, cx| tab.improve(None, cx)))
        });
        let open = Button::new("open-file")
            .small()
            .label("Open")
            .on_click(cx.listener(|tab, _, _, cx| tab.see(1, cx)));
        v_flex()
            .gap_3()
            .child(
                h_flex()
                    .items_start()
                    .gap_2()
                    .child(div().flex_1().min_w_0().child(file.path.clone()))
                    .child(close),
            )
            .child(draw_score(file.health(), cx).text_lg())
            .child(quiet(facts(file).join(" · "), cx).text_sm())
            .child(h_flex().gap_2().children(improve).child(open))
    }
}

/// What is good to know about the file.
fn facts(file: &AnalysedFile) -> Vec<String> {
    let count = |count: u32, one: &str, many: &str| match count {
        1 => format!("1 {one}"),
        count => format!("{count} {many}"),
    };
    let users = || count(file.users, "file imports it", "files import it");
    let mut facts = vec![
        count(file.lines(), "line", "lines"),
        file.technology().map_or_else(users, Into::into),
    ];
    if let Some(score) = &file.score {
        let (code, history) = (score.structure_deduction, score.history_deduction);
        facts.push(format!(
            "loses {code:.1} for what is in it and {history:.1} for its history"
        ));
    }
    if let Some(changes) = &file.changes {
        facts.push(count(
            changes.commits_recent,
            "recent commit",
            "recent commits",
        ));
        facts.push(count(
            changes.fix_commits,
            "corrected a mistake",
            "corrected mistakes",
        ));
        if let Some(owner) = &changes.owner {
            let share = changes.owner_share_per_mille / 10;
            facts.push(format!("{share}% by {}", owner.name));
        }
    }
    facts
}

fn draw_issue(issue: &Issue<'_>, cx: &mut Context<HealthTab>) -> impl IntoElement + use<> {
    let id = issue.id().to_owned();
    let improve = Button::new(SharedString::from(format!("improve {id}")))
        .ghost()
        .xsmall()
        .label("Only this one")
        .tooltip("Improve only this with the agent")
        .on_click(cx.listener(move |tab, _, _, cx| tab.improve(Some(&id), cx)));
    let (first, last) = issue.lines();
    let lines = match first == last {
        true => format!("Line {first}"),
        false => format!("Lines {first} to {last}"),
    };
    let place = (!issue.is_whole_file()).then(|| {
        Button::new(SharedString::from(format!("see {}", issue.id())))
            .link()
            .xsmall()
            .label(lines)
            .on_click(cx.listener(move |tab, _, _, cx| tab.see(first, cx)))
    });
    let points = (issue.points > 0.).then(|| quiet(format!("−{:.2}", issue.points), cx));
    v_flex()
        .gap_1()
        .pb_3()
        .text_sm()
        .border_b_1()
        .border_color(cx.theme().border)
        .child(
            h_flex()
                .gap_2()
                .child(draw_dot(issue.severity(), cx))
                .child(div().font_weight(FontWeight::BOLD).child(issue.name()))
                .child(quiet(place_of(issue), cx).flex_1().min_w_0().truncate())
                .children(points),
        )
        .child(issue.reason().to_owned())
        .child(quiet(issue.how_to_fix(), cx))
        .child(h_flex().gap_2().children(place).child(improve))
}

fn place_of(issue: &Issue<'_>) -> String {
    let otherwise = if issue.is_whole_file() {
        "whole file"
    } else {
        ""
    };
    issue.place().unwrap_or(otherwise).into()
}

fn draw_functions(
    file: &AnalysedFile,
    cx: &Context<HealthTab>,
) -> Option<impl IntoElement + use<>> {
    let functions = file.functions();
    if functions.is_empty() {
        return None;
    }
    let lines = functions.into_iter().take(FUNCTIONS).map(|function| {
        let first = function.start_line;
        // Two functions can have the same name.
        let name = format!("{first}: {}", function.qualified_name);
        draw_line("function", &name, cx)
            .px_0()
            .child(wide().child(function.qualified_name.clone()))
            .child(column(4.).child(format!("{} ways", function.ccn)))
            .child(column(5.).child(format!("{} lines", function.nloc)))
            .on_click(cx.listener(move |tab, _, _, cx| tab.see(first, cx)))
    });
    let lines: Vec<_> = lines.collect();
    let list = v_flex()
        .gap_1()
        .child(heading("Functions with the most ways through them", cx))
        .children(lines);
    Some(list)
}
