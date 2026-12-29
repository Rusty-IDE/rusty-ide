//! Puts what the core asks into words, with the answers the user can pick.

use rusty_core::protocol::{
    Action, Approval, ApprovalRequest, FileRisk, Grant, Question, Risk, StepEnd, WhyRisky,
};

use super::user::Reply;

/// Something the user has to answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ask {
    /// The question.
    pub title: String,
    /// What exactly it is about, such as the command. Can be empty.
    pub details: String,
    /// What to be careful about.
    pub warning: Option<&'static str>,
    /// The answers. The first one is what most people want.
    pub choices: Vec<Choice>,
    /// Whether the user can also write an answer.
    pub takes_text: bool,
}

/// An answer to pick.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    pub label: String,
    /// What it means. Can be empty.
    pub explanation: String,
    pub(crate) reply: Reply,
}

impl Ask {
    /// Whether the agent may do something.
    pub(super) fn approval(request: &ApprovalRequest) -> Self {
        let (title, details) = described(&request.action);
        let choice = |label: String, approval| Choice {
            label,
            explanation: String::new(),
            reply: Reply::Approval(approval),
        };
        let mut choices = vec![choice("Allow".into(), Approval::Once)];
        if let Some(grant) = &request.grant {
            let label = match grant {
                Grant::Program(program) => format!("Allow {program} in this session"),
                Grant::ExactCommand { .. } => "Allow this command in this session".into(),
            };
            choices.push(choice(label, Approval::ForSession));
        }
        choices.push(choice("Refuse".into(), Approval::Refused(None)));
        let warning = matches!(request.risk, Risk::Destructive).then_some(
            "This can delete or publish something, or change things outside the project.",
        );
        Self {
            title,
            details,
            warning,
            choices,
            takes_text: false,
        }
    }

    /// A question of the agent.
    pub(super) fn question(question: Question) -> Self {
        let answers = std::iter::once(question.recommended).chain(question.others);
        let choices = answers.map(|answer| Choice {
            reply: Reply::Text(answer.label.clone()),
            label: answer.label,
            explanation: answer.explanation.unwrap_or_default(),
        });
        Self {
            title: question.text,
            details: String::new(),
            warning: None,
            choices: choices.collect(),
            takes_text: true,
        }
    }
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
