//! Draws what the agent asks: whether it may do something, or a question.

use gpui_kit::{
    component::{
        button::{Button, ButtonVariants as _},
        h_flex, v_flex, ActiveTheme as _, Sizable as _,
    },
    *,
};
use rusty_core::protocol::{
    Action, Approval, ApprovalRequest, FileRisk, Grant, Question, Risk, StepEnd, WhyRisky,
};

use super::{transcript::Item, Asked, Chat};

impl Chat {
    /// The first request that waits. The next one follows when it is answered.
    pub(super) fn draw_request(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let request = self.requests.first()?;
        let card = v_flex()
            .id("request")
            .w_full()
            .max_h(rems(24.))
            .overflow_y_scroll()
            .p_3()
            .gap_3()
            .border_1()
            .border_color(cx.theme().warning)
            .rounded(cx.theme().radius_lg);
        Some(match &request.asked {
            Asked::Approval(approval) => card.children(draw_approval(approval, cx)),
            Asked::Question(question) => card.children(draw_question(question, cx)),
        })
    }

    fn decide(&mut self, approval: Approval, cx: &mut Context<Self>) {
        if !self.requests.is_empty() {
            self.requests.remove(0).decide(approval);
        }
        cx.notify();
    }

    fn pick(&mut self, answer: String, cx: &mut Context<Self>) {
        if !self.requests.is_empty() {
            self.requests.remove(0).say(answer.clone());
        }
        self.add(Item::User(answer), cx);
    }
}

fn draw_approval(request: &ApprovalRequest, cx: &mut Context<Chat>) -> Vec<AnyElement> {
    let (title, details) = described(&request.action);
    let decide = |approval: Approval| {
        cx.listener(move |chat: &mut Chat, _: &ClickEvent, _, cx| {
            chat.decide(approval.clone(), cx);
        })
    };
    let allow = Button::new("allow").primary().small().label("Allow");
    let refuse = Button::new("refuse").small().label("Refuse");
    let session = request.grant.as_ref().map(|grant| {
        let label = match grant {
            Grant::Program(program) => format!("Allow {program} in this session"),
            Grant::ExactCommand { .. } => "Allow this command in this session".into(),
        };
        let session = Button::new("allow-session").small().label(label);
        session.on_click(decide(Approval::ForSession))
    });
    let buttons = h_flex()
        .gap_2()
        .child(allow.on_click(decide(Approval::Once)))
        .children(session)
        .child(refuse.on_click(decide(Approval::Refused(None))));
    let harm = matches!(request.risk, Risk::Destructive).then(|| {
        div()
            .text_sm()
            .text_color(cx.theme().danger)
            .child("This can delete or publish something, or change things outside the project.")
            .into_any_element()
    });
    let details = div()
        .font_family(cx.theme().mono_font_family.clone())
        .text_sm()
        .child(details);
    let mut parts = vec![div().child(title).into_any_element()];
    parts.push(details.into_any_element());
    parts.extend(harm);
    parts.push(buttons.into_any_element());
    parts
}

/// What the agent wants to do, and the details.
fn described(action: &Action) -> (String, String) {
    match action {
        Action::RunCommand(command) => {
            let line = command.in_one_line();
            let folder = command.folder.as_str();
            let place = if folder.is_empty() || folder == "." {
                "Run this command?".into()
            } else {
                format!("Run this command in {folder}?")
            };
            (place, line)
        }
        Action::TypeLine { program, line } => (format!("Type this into {program}?"), line.clone()),
        Action::ChangeFiles(files) => {
            let files: Vec<_> = files.iter().map(risky).collect();
            ("Change these files?".into(), files.join("\n\n"))
        }
        Action::EndStep {
            step, end, report, ..
        } => {
            let title = match end {
                StepEnd::Skipped => format!("Leave out the step “{step}”?"),
                StepEnd::Proven | StepEnd::Agreed | StepEnd::NotProven => {
                    format!("Is the step “{step}” done?")
                }
            };
            (title, report.clone())
        }
    }
}

fn risky(file: &FileRisk) -> String {
    let path = file.path.as_str();
    match &file.why {
        WhyRisky::MostIsLost { lost, of, first } => {
            let first = first.join("\n");
            format!("{path}: {lost} of {of} lines would be gone, such as:\n{first}")
        }
        WhyRisky::HoldsSecrets => {
            format!("{path}: it holds passwords or keys, and Git usually has no copy.")
        }
    }
}

fn draw_question(question: &Question, cx: &mut Context<Chat>) -> Vec<AnyElement> {
    let answers = std::iter::once(&question.recommended).chain(&question.others);
    let answers = answers.enumerate().map(|(place, answer)| {
        let label = answer.label.clone();
        let pick = cx.listener(move |chat: &mut Chat, _: &ClickEvent, _, cx| {
            chat.pick(label.clone(), cx);
        });
        let button = Button::new(("answer", place)).small().on_click(pick);
        let button = match place {
            0 => button
                .primary()
                .label(format!("{} (recommended)", answer.label)),
            _ => button.label(answer.label.clone()),
        };
        let why = answer.explanation.clone().map(|why| {
            div()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(why)
        });
        v_flex().items_start().gap_1().child(button).children(why)
    });
    let answers: Vec<_> = answers.map(IntoElement::into_any_element).collect();
    let hint = div()
        .text_sm()
        .text_color(cx.theme().muted_foreground)
        .child("Or write your own answer below.");
    let mut parts = vec![div().child(question.text.clone()).into_any_element()];
    parts.extend(answers);
    parts.push(hint.into_any_element());
    parts
}
