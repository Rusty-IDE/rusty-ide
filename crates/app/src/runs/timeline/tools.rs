//! The uses of tools: what was asked for, whether it was allowed, and what came of it.

use std::time::Duration;

use rusty_core::protocol::{
    Action, Approval, ApprovalRequest, ApprovalSource, CallDecision, CallId, CheckRanResult, Fact,
    FilePart, SavedEvent, ToolArguments, ToolOutcome, WorkTime,
};

use crate::{
    chats::about,
    runs::words::{count, duration, first_line},
};

use super::{Content, How, Kind, Row, Step, Steps};

/// Every tool waits for a moment.
const WORTH_TELLING: Duration = Duration::from_millis(100);

impl Steps<'_> {
    pub(super) fn tool_decided(
        &mut self,
        call: &CallId,
        decision: &CallDecision,
        event: SavedEvent,
    ) {
        let request = self.calls.get(call).and_then(|call| call.request.clone());
        let (name, arguments) = match (request, decision) {
            (Some(request), _) => (request.name, request.arguments),
            (None, CallDecision::Run(run)) => {
                let arguments = ToolArguments::Json(run.arguments.clone());
                (run.tool.0.clone(), arguments)
            }
            (None, CallDecision::Refuse(_)) => {
                ("Unknown tool".into(), ToolArguments::Json(().into()))
            }
        };
        let place = self.begin(Kind::Tool, name, event);
        self.calls.entry(call.clone()).or_default().step = Some(place);
        let step = &mut self.steps[place];
        step.about = about(&arguments);
        if let CallDecision::Refuse(refusal) = decision {
            step.how = How::Failed;
            step.tell(
                "Why it was refused",
                Content::Text(refusal.reason.0.clone()),
            );
        }
        step.tell("Arguments", Content::Code(in_full(&arguments)));
    }

    pub(super) fn approval_answered(
        &mut self,
        request: &ApprovalRequest,
        (approval, from): (&Approval, ApprovalSource),
        event: SavedEvent,
    ) {
        let answer = answer(approval, from);
        let now = self.since_begin(event.at);
        let call = request.call.as_ref().and_then(|call| self.calls.get(call));
        let asked = call.and_then(|call| call.step);
        // It may ask more than once.
        let before = call.and_then(|call| call.permissions.last().copied());
        let before = before.or(asked);
        let began = before.map_or(now, |place| match &self.steps[place] {
            earlier if earlier.kind == Kind::Approval => earlier.end(),
            tool => tool.from,
        });
        if let Some(place) = asked {
            let row = Row::new(answer.clone(), "");
            self.steps[place].tell("Permission", Content::Rows(vec![row]));
        }
        // What was allowed before needs no line of its own.
        if from == ApprovalSource::Remembered {
            return;
        }
        let how = match approval {
            Approval::Once | Approval::ForSession => How::Done,
            Approval::Refused(_) => How::Failed,
        };
        let place = self.begin(Kind::Approval, "Permission", event);
        if let Some(call) = request
            .call
            .as_ref()
            .and_then(|call| self.calls.get_mut(call))
        {
            call.permissions.push(place);
        }
        let step = &mut self.steps[place];
        step.from = began;
        step.took = Some(now.saturating_sub(step.from));
        step.how = how;
        step.about = format!("{answer}: {}", first_line(&wanted(&request.action)));
        step.tell("What was asked", Content::Code(wanted(&request.action)));
        if let Approval::Refused(Some(why)) = approval {
            step.tell("Why not", Content::Text(why.0.clone()));
        }
    }

    pub(super) fn tool_finished(
        &mut self,
        call: &CallId,
        (facts, worked): (&[Fact], Option<WorkTime>),
        event: SavedEvent,
    ) {
        let Some(call) = self.calls.get(call) else {
            return;
        };
        let (outcome, permissions) = (call.outcome, call.permissions.clone());
        let Some(place) = call.step else {
            return;
        };
        let how = match outcome {
            // A result is saved before its event, so there always is one.
            Some(ToolOutcome::Done { .. }) | None => How::Done,
            Some(ToolOutcome::Failed { .. }) => How::Failed,
            Some(ToolOutcome::Stopped { .. }) => How::Stopped,
        };
        self.end(place, how, event);
        if let Some(worked) = worked {
            self.really_worked(place, &permissions, worked);
        }
        let step = &mut self.steps[place];
        tell_facts(step, facts);
        if let Some(outcome) = outcome {
            step.tell("Result", Content::Code(text_of(outcome).into()));
        }
    }

    /// A tool can wait for those before it, and its result for those beside it. Neither is its own time.
    fn really_worked(&mut self, place: usize, permissions: &[usize], worked: WorkTime) {
        let (from, to) = (self.since_begin(worked.from), self.since_begin(worked.to));
        let step = &mut self.steps[place];
        let waited = from.saturating_sub(step.from);
        step.from = from;
        step.took = Some(to.saturating_sub(from));
        if waited >= WORTH_TELLING {
            let row = Row::new("Waited for other tools", duration(waited));
            step.tell("Time", Content::Rows(vec![row]));
        }
        for place in permissions {
            let step = &mut self.steps[*place];
            // Nobody is asked before the tool works.
            let asked = step.from.max(from);
            step.took = Some(step.end().saturating_sub(asked));
            step.from = asked;
        }
    }
}

pub(super) fn tell_facts(step: &mut Step, facts: &[Fact]) {
    step.tell(
        "What it did",
        Content::Rows(facts.iter().filter_map(did).collect()),
    );
}

/// What a tool said, for the model.
pub(super) fn text_of(outcome: &ToolOutcome) -> &str {
    match outcome {
        ToolOutcome::Done { text, .. } | ToolOutcome::Failed { text, .. } => text,
        ToolOutcome::Stopped { .. } => "",
    }
}

fn in_full(arguments: &ToolArguments) -> String {
    match arguments {
        ToolArguments::Json(json) => {
            serde_json::to_string_pretty(json).unwrap_or_else(|_| json.to_string())
        }
        ToolArguments::Broken { text, problem } => format!("{problem}\n\n{text}"),
    }
}

fn answer(approval: &Approval, from: ApprovalSource) -> String {
    let who = match from {
        ApprovalSource::User => "by you",
        ApprovalSource::AutoMode => "by Auto mode",
        ApprovalSource::Nobody => "because nobody could be asked",
        ApprovalSource::Remembered => "by you, earlier in this session",
    };
    match approval {
        Approval::Once | Approval::ForSession if from == ApprovalSource::Remembered => {
            format!("Allowed {who}")
        }
        Approval::Once => format!("Allowed once {who}"),
        Approval::ForSession => format!("Allowed for the session {who}"),
        Approval::Refused(_) => format!("Refused {who}"),
    }
}

fn wanted(action: &Action) -> String {
    match action {
        Action::RunCommand(command) => command.in_one_line(),
        Action::TypeLine { program, line } => format!("{line}\n\nin {program}"),
        Action::ChangeFiles(files) => {
            let files = files.iter().map(|file| file.path.as_str());
            files.collect::<Vec<_>>().join("\n")
        }
        Action::EndStep {
            workflow,
            step,
            report,
            ..
        } => format!("End the step {step} of {workflow}\n\n{report}"),
    }
}

/// `None` for what other parts of the step already say.
fn did(fact: &Fact) -> Option<Row> {
    Some(match fact {
        Fact::FileRead { path, part, .. } => {
            let part = match part {
                FilePart::Whole => "all of it".into(),
                FilePart::Lines { from, to } => format!("lines {from} to {to}"),
            };
            Row::new("Read", path.as_str()).note(part)
        }
        Fact::Searched { text } => Row::new("Searched for", text),
        Fact::TasksSet { tasks } => Row::new("Set the plan", count(tasks.len() as u64, "task")),
        Fact::FileChanged { path, .. } => Row::new("Changed", path.as_str()),
        Fact::FileDeleted { path } => Row::new("Deleted", path.as_str()),
        Fact::CommandRan { command, exit } => {
            let exit = exit.map_or("stopped".into(), |code| format!("exit code {code}"));
            Row::new("Ran", command).note(exit)
        }
        Fact::CheckRan { name, result, .. } => {
            let result = match result {
                CheckRanResult::Passed => "passed",
                CheckRanResult::Failed => "failed",
            };
            Row::new("Checked", name).note(result)
        }
        Fact::GuidelineBroken { rule, path, .. } => {
            Row::new("Broke a rule", rule).note(path.as_str())
        }
        Fact::UserAnswered { question, answer } => Row::new("You answered", answer).note(question),
        Fact::SkillOpened { skill, .. } => Row::new("Opened the skill", &skill.0),
        Fact::CaseSaved { case, .. } => Row::new("Saved the investigation", case),
        Fact::WorkflowStepEnded(_) => Row::new("Ended", "a step of the workflow"),
        Fact::WorkflowWaits => return None,
    })
}
