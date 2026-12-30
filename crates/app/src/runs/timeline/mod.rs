//! What happened in a run, from the first step to the last.
//!
//! [`Steps`] reads the events one after the other. Something that takes time begins with one event and ends with a later one, so a
//! step is open until then. `replies.rs` does this for the model, `tools.rs` for the tools, and `others.rs` for everything else.

mod others;
mod replies;
mod step;
mod tools;

use std::{collections::HashMap, time::Duration};

use rusty_core::protocol::{
    CallId, Entry, JobId, Reply, RunId, SavedEntry, SavedEvent, Timestamp, ToolCallRequest,
    ToolOutcome,
};

pub use self::step::{Content, How, Kind, Row, Section, Step, StepId};

/// The steps of a run.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Timeline {
    pub steps: Vec<Step>,
    /// From the beginning of the first step to the end of the last one.
    pub length: Duration,
}

impl Timeline {
    /// `now` is how long the run works already. `None` when it is over.
    pub(super) fn new(steps: Vec<Step>, now: Option<Duration>) -> Self {
        let ends = steps.iter().map(Step::end);
        Self {
            length: ends.chain(now).max().unwrap_or_default(),
            steps,
        }
    }
}

/// Makes the steps of one run.
pub(super) struct Steps<'a> {
    /// When the run began that the user looks at. A helper began later.
    began: Timestamp,
    run: RunId,
    depth: usize,
    steps: Vec<Step>,
    /// What the models said, in the order of the replies.
    replies: std::vec::IntoIter<&'a Reply>,
    calls: HashMap<CallId, Call<'a>>,
    /// Where the steps are that can still end.
    model: Option<usize>,
    pause: Option<usize>,
    jobs: HashMap<JobId, usize>,
    helpers: HashMap<RunId, usize>,
}

/// What the chat knows about a use of a tool, and which step it is.
#[derive(Default)]
struct Call<'a> {
    request: Option<ToolCallRequest>,
    outcome: Option<&'a ToolOutcome>,
    step: Option<usize>,
    /// Every time somebody was asked about it.
    permissions: Vec<usize>,
}

impl<'a> Steps<'a> {
    /// `entries` are those that the run added to its chat.
    pub fn new(
        began: Timestamp,
        run: RunId,
        depth: usize,
        entries: impl Iterator<Item = &'a SavedEntry>,
    ) -> Self {
        let mut replies = Vec::new();
        let mut calls = HashMap::<CallId, Call<'a>>::new();
        for saved in entries {
            match &saved.entry {
                Entry::Reply(reply) => {
                    for request in reply.tool_calls() {
                        let call = calls.entry(request.call.clone()).or_default();
                        call.request = Some(request);
                    }
                    replies.push(reply);
                }
                Entry::ToolResult { call, outcome } => {
                    calls.entry(call.clone()).or_default().outcome = Some(outcome);
                }
                _ => {}
            }
        }
        Self {
            began,
            run,
            depth,
            steps: Vec::new(),
            replies: replies.into_iter(),
            calls,
            model: None,
            pause: None,
            jobs: HashMap::new(),
            helpers: HashMap::new(),
        }
    }

    pub fn read(mut self, events: Vec<SavedEvent>) -> Vec<Step> {
        for event in events {
            self.add(event);
        }
        self.steps
    }

    /// Begins a step with this event.
    fn begin(&mut self, kind: Kind, name: impl Into<String>, event: SavedEvent) -> usize {
        let id = (self.run, event.sequence.0);
        let mut step = Step::new(id, kind, name, self.since_begin(event.at));
        step.depth = self.depth;
        step.events.push(event);
        self.steps.push(step);
        self.steps.len() - 1
    }

    /// Ends a step with this event.
    fn end(&mut self, place: usize, how: How, event: SavedEvent) -> &mut Step {
        let now = self.since_begin(event.at);
        let step = &mut self.steps[place];
        step.took = Some(now.saturating_sub(step.from));
        step.how = how;
        step.events.push(event);
        step
    }

    /// Adds something that happened in one moment.
    fn moment(&mut self, name: impl Into<String>, how: How, event: SavedEvent) -> &mut Step {
        let place = self.begin(Kind::Note, name, event);
        let step = &mut self.steps[place];
        step.took = Some(Duration::ZERO);
        step.how = how;
        step
    }

    fn since_begin(&self, at: Timestamp) -> Duration {
        (at - self.began).to_std().unwrap_or_default()
    }
}
