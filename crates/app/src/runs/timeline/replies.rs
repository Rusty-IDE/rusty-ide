//! The calls of the model: what it read, what it answered, and what that used.

use rusty_core::protocol::{
    BuildReport, CompactionMethod, CompactionReport, PartName, PartOutcome, PartReport, Reply,
    ReplyPart, RunEvent, SavedEvent, StopReason, Usage,
};

use crate::{
    chats::about,
    runs::{
        words::{cost, first_line, tokens},
        Used,
    },
};

use super::{Content, How, Kind, Row, Steps};

impl Steps<'_> {
    /// From here on the provider works on the reply.
    pub(super) fn model_asked(&mut self, report: &BuildReport, event: SavedEvent) {
        // Before the first call there is nothing it could differ from.
        let is_first = !self.steps.iter().any(|step| step.kind == Kind::Model);
        let changed = if is_first {
            &[]
        } else {
            report.changed.as_slice()
        };
        let place = self.begin(Kind::Model, "Model", event);
        self.model = Some(place);
        let step = &mut self.steps[place];
        step.tell("What it received", Content::Rows(input(report, changed)));
    }

    pub(super) fn model_replied(&mut self, usage: &Usage, stop: &StopReason, event: SavedEvent) {
        let reply = self.replies.next();
        let Some(place) = self.model.take() else {
            return;
        };
        let how = match stop {
            StopReason::Finished | StopReason::ToolCalls => How::Done,
            StopReason::Stopped => How::Stopped,
            StopReason::OutputLimit | StopReason::Refused | StopReason::Other(_) => How::Failed,
        };
        let step = self.end(place, how, event);
        let received = std::mem::take(&mut step.sections);
        if let Some(reply) = reply {
            step.about = summary(reply);
            step.tell("Answer", Content::Text(reply.text()));
            step.tell("Tools it asked for", Content::Rows(asked_for(reply)));
            step.tell("Thinking", Content::Text(thinking(reply)));
        }
        if how == How::Failed {
            step.tell("Why it stopped", Content::Text(why(stop)));
        }
        step.tell("Tokens", Content::Rows(used(usage)));
        step.sections.extend(received);
    }

    pub(super) fn shortened(&mut self, report: &CompactionReport, event: SavedEvent) {
        let how = match report.method {
            CompactionMethod::OldCopies => "older copies of files were left out",
            CompactionMethod::Summary => "a model wrote a summary of the older part",
            CompactionMethod::LeftOut => "the older part was left out",
        };
        let (before, after) = (tokens(report.before.0), tokens(report.after.0));
        let rows = vec![
            Row::new("Before", before.clone()),
            Row::new("After", after.clone()),
            Row::new("Entries no longer in full", report.entries.to_string()),
            Row::new("Older entries kept in full", report.kept.to_string()),
        ];
        let step = self.moment("Conversation shortened", How::Done, event);
        step.about = format!("{before} → {after} tokens, {how}");
        step.tell("Size in tokens", Content::Rows(rows));
        step.tell("Tokens", Content::Rows(used(&report.usage)));
    }

    pub(super) fn tools_asked_model(&mut self, usage: &Usage, event: SavedEvent) {
        let step = self.moment("Small model", How::Done, event);
        step.about = format!(
            "Tools asked it, {} tokens",
            tokens(Used::from(usage).total())
        );
        step.tell("Tokens", Content::Rows(used(usage)));
    }

    /// The model that the last call was meant for never answered.
    pub(super) fn model_is_silent(&mut self, end: &SavedEvent) {
        if let Some(place) = self.model.take() {
            let how = match &end.event {
                RunEvent::Finished(outcome) => super::others::how(outcome),
                _ => How::Stopped,
            };
            self.steps[place].about = "No reply".into();
            self.close(place, how, end);
        }
    }
}

/// What it said, or what it wants to do.
fn summary(reply: &Reply) -> String {
    let text = reply.text();
    let line = first_line(&text);
    if !line.is_empty() {
        return line.into();
    }
    let names = reply.tool_calls().into_iter().map(|call| call.name);
    names.collect::<Vec<_>>().join(", ")
}

fn asked_for(reply: &Reply) -> Vec<Row> {
    let calls = reply.tool_calls().into_iter();
    let calls = calls.map(|call| Row::new(call.name, about(&call.arguments)));
    calls.collect()
}

fn thinking(reply: &Reply) -> String {
    let thoughts = reply.parts.iter().filter_map(|part| match part {
        ReplyPart::Thinking(text) => Some(text.as_str()),
        ReplyPart::Text(_) | ReplyPart::ToolCall(_) => None,
    });
    thoughts.collect::<Vec<_>>().join("\n\n")
}

fn why(stop: &StopReason) -> String {
    match stop {
        StopReason::OutputLimit => "It wrote as much as it may, so the answer is cut off.".into(),
        StopReason::Refused => "It or its provider refused to answer.".into(),
        StopReason::Other(why) => why.clone(),
        StopReason::Finished | StopReason::ToolCalls | StopReason::Stopped => String::new(),
    }
}

/// Only what the provider said.
pub(super) fn used(usage: &Usage) -> Vec<Row> {
    let used = Used::from(usage);
    let row = |name, number| Row::new(name, tokens(number));
    let thinking = usage
        .thinking
        .map(|one| row("Thinking, part of the output", one.0));
    let input = usage.input.map(|_| row("New input", used.new_input()));
    let cached = usage
        .cached
        .map(|_| row("Input from the cache", used.cached));
    let output = usage.output.map(|_| row("Output", used.output));
    let cost = usage.cost.as_ref().map(|one| Row::new("Cost", cost(one.0)));
    let rows = [input, cached, output, thinking, cost];
    rows.into_iter().flatten().collect()
}

fn input(report: &BuildReport, changed: &[PartName]) -> Vec<Row> {
    let part = |part: &PartReport| {
        let is_new = changed.contains(&part.name);
        let size = match &part.outcome {
            PartOutcome::LeftOut(_) => "—".into(),
            PartOutcome::Included | PartOutcome::Shortened(_) => tokens(part.size.0),
        };
        let note = match &part.outcome {
            PartOutcome::Included if is_new => "changed since the last call".into(),
            PartOutcome::Included => String::new(),
            PartOutcome::Shortened(why) => format!("shortened: {}", why.0),
            PartOutcome::LeftOut(why) => format!("left out: {}", why.0),
        };
        Row::new(part.name.0.replace(['-', '_'], " "), size).note(note)
    };
    let total = Row::new("All of it", tokens(report.total.0)).note("the parts are estimates");
    let parts = report.parts.iter().map(part);
    std::iter::once(total).chain(parts).collect()
}
