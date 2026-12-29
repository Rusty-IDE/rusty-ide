//! What Auto mode answers in place of the user, when the user turned it on.
//!
//! # Why it is built this way
//! This is the only place that decides it, so what Auto mode may do can be read here. It says yes only once each time, so that
//! nothing stays allowed when the user turns it off.
//!
//! # Known weaknesses
//! - It also allows what deletes or publishes something, such as `git push`. The user is told so before turning it on.

use rusty_core::protocol::{Action, Approval, ApprovalRequest, Question};

use super::user::Reply;

/// An answer, and how the chat tells the user about it.
pub struct AutoAnswer {
    pub reply: Reply,
    pub note: String,
}

impl AutoAnswer {
    /// Allows it. `None` when only the user can.
    pub fn approval(request: &ApprovalRequest) -> Option<Self> {
        let what = match &request.action {
            Action::RunCommand(command) => command.in_one_line(),
            Action::TypeLine { program, line } => format!("typing into {program}: {line}"),
            Action::ChangeFiles(files) => {
                let files: Vec<_> = files.iter().map(|file| file.path.as_str()).collect();
                format!("a risky change of {}", files.join(", "))
            }
            // Whoever wrote the workflow wants the user to look.
            Action::EndStep { .. } => return None,
        };
        Some(Self {
            reply: Reply::Approval(Approval::Once),
            note: format!("Auto mode allowed {what}"),
        })
    }

    /// Takes what the agent recommends.
    pub fn question(question: &Question) -> Self {
        let answer = &question.recommended.label;
        Self {
            reply: Reply::Text(answer.clone()),
            note: format!("{}\nAuto mode answered: {answer}", question.text),
        }
    }
}
