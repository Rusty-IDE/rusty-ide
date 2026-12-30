//! Every other event, and which part of the timeline takes it.

use rusty_core::protocol::{
    CheckReport, CheckResult, GoalReview, GoalVerdict, JobResult, Rejection, Ruling, RunEvent,
    RunOutcome, RunPass, SavedEvent, ToolOutcome,
};

use crate::{
    chats::wrong,
    runs::words::{count, first_line},
};

use super::{
    replies::used,
    tools::{tell_facts, text_of},
    Content, How, Kind, Row, Step, Steps,
};

impl Steps<'_> {
    pub(super) fn add(&mut self, saved: SavedEvent) {
        let event = saved.event.clone();
        match &event {
            RunEvent::InputBuilt(report) => self.model_asked(report, saved),
            RunEvent::ModelReplied { usage, stop } => self.model_replied(usage, stop, saved),
            RunEvent::Compacted(report) => self.shortened(report, saved),
            RunEvent::ToolsAskedModel { usage } => self.tools_asked_model(usage, saved),
            RunEvent::ToolDecided { call, decision } => self.tool_decided(call, decision, saved),
            RunEvent::ApprovalAnswered {
                request,
                approval,
                from,
            } => self.approval_answered(request, (approval, *from), saved),
            RunEvent::ToolFinished {
                call,
                facts,
                worked,
            } => self.tool_finished(call, (facts, *worked), saved),
            RunEvent::FinishChecked(reports) => self.checked(reports, saved),
            RunEvent::AgentStarted { .. }
            | RunEvent::AgentFinished { .. }
            | RunEvent::JobStarted(_)
            | RunEvent::JobFinished(_)
            | RunEvent::Paused
            | RunEvent::Resumed => self.beside(&event, saved),
            RunEvent::Finished(outcome) => self.finished(outcome, saved),
            _ => self.note(&event, saved),
        }
    }

    /// What goes on beside the model and its tools, or holds them.
    fn beside(&mut self, event: &RunEvent, saved: SavedEvent) {
        match event {
            RunEvent::AgentStarted {
                run,
                conversation,
                task,
                ..
            } => {
                let place = self.begin(Kind::Helper, "Helper", saved);
                self.helpers.insert(*run, place);
                let step = &mut self.steps[place];
                step.about = first_line(task).into();
                step.helper = Some((*run, *conversation));
                step.tell("Its task", Content::Text(task.clone()));
            }
            RunEvent::AgentFinished {
                run,
                outcome,
                usage,
            } => {
                if let Some(place) = self.helpers.remove(run) {
                    let step = self.end(place, how(outcome), saved);
                    step.tell("How it ended", Content::Text(ending(outcome)));
                    step.tell("Tokens", Content::Rows(used(usage)));
                }
            }
            RunEvent::JobStarted(info) => {
                let place = self.begin(Kind::Job, "In the background", saved);
                self.jobs.insert(info.job, place);
                self.steps[place].about.clone_from(&info.label);
            }
            RunEvent::JobFinished(result) => self.job_finished(result, saved),
            RunEvent::Paused => self.pause = Some(self.begin(Kind::Pause, "Pause", saved)),
            _ => {
                if let Some(place) = self.pause.take() {
                    self.end(place, How::Done, saved);
                }
            }
        }
    }

    fn job_finished(&mut self, result: &JobResult, saved: SavedEvent) {
        let Some(place) = self.jobs.remove(&result.info.job) else {
            return;
        };
        let how = match &result.outcome {
            ToolOutcome::Done { .. } => How::Done,
            ToolOutcome::Failed { .. } => How::Failed,
            ToolOutcome::Stopped { .. } => How::Stopped,
        };
        let step = self.end(place, how, saved);
        tell_facts(step, result.outcome.facts());
        step.tell("Result", Content::Code(text_of(&result.outcome).into()));
    }

    fn checked(&mut self, reports: &[CheckReport], saved: SavedEvent) {
        let is_wrong = |report: &&CheckReport| report.result != CheckResult::Passed;
        let failed: Vec<_> = reports.iter().filter(is_wrong).collect();
        let how = if failed.is_empty() {
            How::Done
        } else {
            How::Failed
        };
        let about = match failed.as_slice() {
            [] => format!("{} passed", count(reports.len() as u64, "check")),
            failed => {
                let failed = failed.iter().map(|report| wrong(&report.check.0));
                failed.collect::<Vec<_>>().join("; ")
            }
        };
        let step = self.moment("Is it done?", how, saved);
        step.kind = Kind::Check;
        step.about = about;
        step.tell("Checks", Content::Rows(reports.iter().map(check).collect()));
    }

    /// What happened in one moment.
    fn note(&mut self, event: &RunEvent, saved: SavedEvent) {
        match event {
            RunEvent::LetIn(pass) => {
                let step = self.moment("Start", How::Done, saved);
                tell_pass(step, pass);
            }
            RunEvent::Rejected(Rejection { reasons }) => {
                let reasons: Vec<_> = reasons.iter().map(|why| why.0.as_str()).collect();
                self.moment("Not allowed to start", How::Failed, saved)
                    .about = reasons.join("; ");
            }
            RunEvent::ServerMissing { server, why } => {
                self.moment("Server missing", How::Failed, saved).about =
                    format!("{server}: {}", why.0);
            }
            RunEvent::ModelPicked(pick) => {
                let step = self.moment("Model picked", How::Done, saved);
                step.about = format!("{}: {}", pick.model.model.0, pick.reason.0);
                step.tell("Tokens", Content::Rows(used(&pick.usage)));
            }
            RunEvent::GoalReviewed(review) => self.goal_reviewed(review, saved),
            RunEvent::MessageRead(_) => {
                self.moment("Message", How::Done, saved).about = "It read what you wrote".into();
            }
            RunEvent::MessagesReturned(messages) => {
                let messages = count(messages.len() as u64, "message");
                self.moment("Message", How::Stopped, saved).about =
                    format!("The run ended before it read {messages}");
            }
            // `add` has a place for each of the others.
            _ => {}
        }
    }

    fn goal_reviewed(&mut self, review: &GoalReview, saved: SavedEvent) {
        let (how, verdict) = match review.verdict {
            GoalVerdict::Done => (How::Done, "It is reached"),
            GoalVerdict::Nearer => (How::Done, "Not yet, but nearer"),
            GoalVerdict::NotNearer => (How::Failed, "Not yet, and no nearer"),
            GoalVerdict::Blocked => (How::Failed, "Only you can help now"),
        };
        let step = self.moment("Goal", how, saved);
        step.kind = Kind::Check;
        step.about = verdict.into();
        step.tell(
            "What the reviewer found",
            Content::Text(review.text.clone()),
        );
    }

    fn finished(&mut self, outcome: &RunOutcome, saved: SavedEvent) {
        self.model_is_silent(&saved);
        for place in 0..self.steps.len() {
            if self.steps[place].took.is_none() {
                self.close(place, How::Stopped, &saved);
            }
        }
        self.moment("End", how(outcome), saved).about = ending(outcome);
    }

    /// Ends a step that has no ending of its own.
    pub(super) fn close(&mut self, place: usize, how: How, end: &SavedEvent) {
        let now = self.since_begin(end.at);
        let step = &mut self.steps[place];
        step.took = Some(now.saturating_sub(step.from));
        step.how = how;
    }
}

pub(super) fn how(outcome: &RunOutcome) -> How {
    match outcome {
        RunOutcome::Completed { .. } => How::Done,
        RunOutcome::Cancelled
        | RunOutcome::Stopped(_)
        | RunOutcome::LimitReached(_)
        | RunOutcome::UsedUp { .. } => How::Stopped,
        RunOutcome::Failed(_) | RunOutcome::Interrupted => How::Failed,
    }
}

fn ending(outcome: &RunOutcome) -> String {
    match outcome {
        RunOutcome::Completed { not_passed } if not_passed.is_empty() => "Done".into(),
        RunOutcome::Completed { not_passed } => {
            let wrong: Vec<_> = not_passed.iter().map(|check| wrong(&check.0)).collect();
            format!("Done, but {}", wrong.join("; "))
        }
        RunOutcome::Cancelled => "You stopped it".into(),
        RunOutcome::LimitReached(why)
        | RunOutcome::Stopped(why)
        | RunOutcome::UsedUp { why, .. }
        | RunOutcome::Failed(why) => why.0.clone(),
        RunOutcome::Interrupted => "It broke off, because the app was closed".into(),
    }
}

fn check(report: &CheckReport) -> Row {
    let name = report.check.0.replace('_', " ");
    match &report.result {
        CheckResult::Passed => Row::new(name, "passed"),
        CheckResult::NotFinished { text } => Row::new(name, "not passed").note(text),
        CheckResult::CouldNotRun(why) => Row::new(name, "did not work").note(&why.0),
    }
}

/// What the run may do.
fn tell_pass(step: &mut Step, pass: &RunPass) {
    let models = pass.models.all().into_iter();
    let models = models.map(|one| format!("{}/{}", one.integration.0, one.model.0));
    let models = models.collect::<Vec<_>>().join(", ");
    step.about.clone_from(&models);
    let mode = format!("{:?}", pass.mode);
    let rows = vec![Row::new("Mode", mode), Row::new("Model", models)];
    step.tell("What was agreed", Content::Rows(rows));
    let warnings: Vec<_> = pass.warnings.iter().map(|why| why.0.as_str()).collect();
    step.tell("Warnings", Content::Text(warnings.join("\n")));
    let (mut allowed, mut refused) = (Vec::new(), Vec::new());
    for rule in &pass.tools {
        match &rule.ruling {
            Ruling::Allowed { .. } => allowed.push(rule.tool.0.as_str()),
            Ruling::Refused(why) => refused.push(Row::new(&rule.tool.0, "").note(&why.0)),
        }
    }
    step.tell("Tools it may use", Content::Text(allowed.join(", ")));
    step.tell("Tools it may not use", Content::Rows(refused));
}
