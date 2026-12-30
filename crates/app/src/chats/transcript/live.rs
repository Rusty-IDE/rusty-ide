//! What is heard while a run works.

use rusty_core::{
    analysis::CODE_NOT_WORSE,
    protocol::{
        CallDecision, CheckReport, CheckResult, LiveEvent, ReplyEvent, RunEvent, Update, WaitingFor,
    },
};

use super::{wrong, Change, Item, ToolState, ToolUse, Transcript};

/// How much output of a tool that still works is kept. The end tells the most.
const LONGEST_OUTPUT: usize = 20_000;

impl Transcript {
    /// Something happened in the run.
    pub fn hear(&mut self, update: &Update) -> Vec<Change> {
        match update {
            Update::Live(LiveEvent::Reply(ReplyEvent::Restarted { .. })) => self.begin_again(),
            Update::Live(event) => self.live(event).into_iter().collect(),
            Update::Saved(saved) => self.happened(&saved.event),
        }
    }

    fn live(&mut self, event: &LiveEvent) -> Option<Change> {
        match event {
            LiveEvent::Reply(ReplyEvent::Text(more)) => Some(self.write(more)),
            LiveEvent::Reply(ReplyEvent::ToolCallReady(call)) => {
                Some(self.add(Item::Tool(ToolUse::new(call))))
            }
            LiveEvent::ToolOutput { call, text } => self.change_tool(&call.0, |tool| {
                tool.output.push_str(text);
                keep_the_end(&mut tool.output);
            }),
            LiveEvent::Warning(why) => Some(self.add(Item::Note(why.0.clone()))),
            LiveEvent::Waiting(what) => waits_for(what).map(|text| self.add(Item::Note(text))),
            LiveEvent::Reply(
                ReplyEvent::Thinking(_)
                | ReplyEvent::ToolCallStarted { .. }
                | ReplyEvent::ToolCallArguments { .. }
                | ReplyEvent::Usage(_)
                | ReplyEvent::Restarted { .. },
            )
            | LiveEvent::WaitOver => None,
        }
    }

    /// The model writes its reply again. What the user wrote in the meantime stays.
    fn begin_again(&mut self) -> Vec<Change> {
        let cut = self.items.split_off(self.reply);
        let kept = cut.into_iter().filter(|item| matches!(item, Item::User(_)));
        let kept: Vec<_> = kept.map(|item| self.add(item)).collect();
        [vec![Change::CutFrom(self.reply)], kept].concat()
    }

    fn write(&mut self, more: &str) -> Change {
        let place = self.items.len();
        match self.items.last_mut() {
            Some(Item::Answer(text)) if place > self.reply => {
                text.push_str(more);
                Change::Grew(place - 1, more.into())
            }
            _ => self.add(Item::Answer(more.into())),
        }
    }

    fn happened(&mut self, event: &RunEvent) -> Vec<Change> {
        match event {
            RunEvent::ModelReplied { .. } => {
                self.reply = self.items.len();
                vec![]
            }
            RunEvent::ToolFinished { call, .. } => {
                let done = self.change_tool(&call.0, |tool| tool.state = ToolState::Done);
                done.into_iter().collect()
            }
            RunEvent::ToolDecided {
                call,
                decision: CallDecision::Refuse(refusal),
            } => {
                let refused = self.change_tool(&call.0, |tool| {
                    tool.state = ToolState::Failed;
                    tool.output.clone_from(&refusal.reason.0);
                });
                refused.into_iter().collect()
            }
            other => {
                let notes = notes(other).into_iter();
                notes.map(|text| self.add(Item::Note(text))).collect()
            }
        }
    }
}

/// What to tell the user about it. Most of what is saved is for looking into a run later, and the end is told in `over`.
fn notes(event: &RunEvent) -> Vec<String> {
    match event {
        RunEvent::LetIn(pass) => pass.warnings.iter().map(|why| why.0.clone()).collect(),
        RunEvent::ModelPicked(pick) => {
            vec![format!(
                "Auto picked {}: {}.",
                pick.model.model.0, pick.reason.0
            )]
        }
        RunEvent::Compacted(_) => vec!["The older part of the chat was shortened.".into()],
        RunEvent::FinishChecked(reports) => reports.iter().filter_map(not_passed).collect(),
        RunEvent::JobStarted(job) => vec![format!("Started in the background: {}", job.label)],
        RunEvent::JobFinished(job) => vec![format!("Ended in the background: {}", job.info.label)],
        RunEvent::ServerMissing { server, why } => {
            vec![format!("The MCP server {server} does not work: {}", why.0)]
        }
        _ => vec![],
    }
}

fn keep_the_end(output: &mut String) {
    let Some(too_much) = output.len().checked_sub(LONGEST_OUTPUT) else {
        return;
    };
    let cut = (too_much..).find(|place| output.is_char_boundary(*place));
    output.drain(..cut.unwrap_or_default());
}

fn not_passed(report: &CheckReport) -> Option<String> {
    match &report.result {
        CheckResult::Passed => None,
        // The agent reads the details, and says why when it stays like this.
        CheckResult::NotFinished { .. } if report.check.0 == CODE_NOT_WORSE => {
            Some(format!("Not good yet: {}.", wrong(&report.check.0)))
        }
        CheckResult::NotFinished { text } => Some(format!("Not finished yet: {text}")),
        CheckResult::CouldNotRun(why) => {
            let check = &report.check.0;
            Some(format!("The check {check} did not work: {}", why.0))
        }
    }
}

/// What to say about it. The user sees a question anyway.
fn waits_for(what: &WaitingFor) -> Option<String> {
    match what {
        WaitingFor::User => None,
        WaitingFor::Compaction => Some("Shortening the older part of the chat…".into()),
        WaitingFor::Jobs(jobs) => {
            let labels: Vec<_> = jobs.iter().map(|job| job.label.as_str()).collect();
            Some(format!("Waiting for {}…", labels.join(", ")))
        }
        WaitingFor::OtherBuild => Some("Waiting for another build in this project…".into()),
        WaitingFor::Provider { .. } => Some("The provider asks us to wait a moment…".into()),
    }
}
