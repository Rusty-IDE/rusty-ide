//! The runs as a list.

use std::{
    collections::HashMap,
    time::{Duration, SystemTime},
};

use jiff::{tz::TimeZone, Timestamp, ZonedDateTime};
use rusty_core::protocol::{ConversationId, RunId, RunSummary};

use crate::chats::ChatId;

use super::{
    words::{first_line, when},
    Use, Used,
};

/// Every run that was saved.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Listed {
    /// Those that a message of the user started, the last one first. The helpers of a run belong to it.
    pub runs: Vec<Run>,
    /// What every run used, those of helpers included.
    pub uses: Vec<Use>,
}

/// A run in the list.
#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    pub id: RunId,
    /// The chat it belongs to.
    pub chat: ChatId,
    /// The first line of its message.
    pub title: String,
    /// The provider and the model.
    pub model: String,
    pub ending: Ending,
    /// How it ended, in a few words.
    pub how: &'static str,
    pub began: SystemTime,
    /// When it began: the time when that was today, and otherwise the day too.
    pub when: String,
    /// How long it took. `None` while it works.
    pub took: Option<Duration>,
    /// How many tools it used, without those of its helpers.
    pub tool_calls: u64,
    /// How many helpers it had.
    pub helpers: u64,
    /// What it used, with its helpers.
    pub used: Used,
}

impl Run {
    /// How long it works until now. `None` when it is over.
    pub(super) fn works_for(&self) -> Option<Duration> {
        let works = self.ending == Ending::Working;
        works.then(|| self.began.elapsed().unwrap_or_default())
    }
}

/// How a run ended, as far as the user picks runs by it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ending {
    Working,
    Done,
    /// Somebody stopped it.
    Stopped,
    /// It could not go on.
    Failed,
}

/// Which runs the user wants to see.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Filter {
    /// A part of the message or of the model.
    pub text: String,
    /// `None` for all.
    pub ending: Option<Ending>,
}

impl Filter {
    pub fn fits(&self, run: &Run) -> bool {
        let wanted = self.text.trim().to_lowercase();
        let has = |text: &str| text.to_lowercase().contains(&wanted);
        let ending = self.ending.is_none_or(|ending| ending == run.ending);
        ending && (has(&run.title) || has(&run.model))
    }
}

impl Listed {
    /// `all` has the last run first.
    pub(super) fn new(all: &[RunSummary], now: &ZonedDateTime) -> Self {
        let mut helpers = Helpers::new();
        for run in all {
            if let Some(parent) = run.parent {
                helpers.entry(parent).or_default().push(run);
            }
        }
        let of_user = all.iter().filter(|run| run.parent.is_none());
        Self {
            runs: of_user.map(|run| listed(run, &helpers, now)).collect(),
            uses: all.iter().map(used_by).collect(),
        }
    }
}

/// The runs of helpers, by the chat that started them.
type Helpers<'a> = HashMap<ConversationId, Vec<&'a RunSummary>>;

fn listed(run: &RunSummary, helpers: &Helpers<'_>, now: &ZonedDateTime) -> Run {
    let (ending, how) = ending(run.outcome.as_deref());
    let (count, used) = with_helpers(run, helpers);
    let title = match first_line(&run.task) {
        "" => "No message",
        line => line,
    };
    Run {
        id: run.run,
        chat: ChatId(run.conversation.0),
        title: title.into(),
        model: model_of(run),
        ending,
        how,
        began: run.started.into(),
        when: when(begin_of(run), now),
        took: run
            .ended
            .map(|ended| (ended - run.started).to_std().unwrap_or_default()),
        tool_calls: run.tool_calls,
        helpers: count,
        used,
    }
}

/// How many helpers a run had, theirs included, and what all of them used together with it.
fn with_helpers(run: &RunSummary, helpers: &Helpers<'_>) -> (u64, Used) {
    // Only one run works in a chat at a time, so a helper belongs to the one that worked when it began.
    let is_its_own = |helper: &&&RunSummary| {
        helper.started >= run.started && run.ended.is_none_or(|ended| helper.started <= ended)
    };
    let of_chat = helpers.get(&run.conversation).into_iter().flatten();
    let own = of_chat.filter(is_its_own);
    own.fold((0, Used::from(&run.usage)), |(count, used), helper| {
        let (more, its) = with_helpers(helper, helpers);
        (count + 1 + more, used + its)
    })
}

fn ending(outcome: Option<&str>) -> (Ending, &'static str) {
    match outcome {
        None => (Ending::Working, "Working"),
        Some("Completed") => (Ending::Done, "Done"),
        Some("Cancelled") => (Ending::Stopped, "Stopped by you"),
        Some("Stopped") => (Ending::Stopped, "Stopped, no progress"),
        Some("LimitReached") => (Ending::Stopped, "Reached a limit"),
        Some("UsedUp") => (Ending::Stopped, "The provider's limit"),
        Some("Interrupted") => (Ending::Failed, "Broke off"),
        Some("Rejected") => (Ending::Failed, "Not allowed to start"),
        Some(_) => (Ending::Failed, "Failed"),
    }
}

fn used_by(run: &RunSummary) -> Use {
    Use {
        day: begin_of(run).to_zoned_datetime(TimeZone::system()).date(),
        model: model_of(run),
        used: Used::from(&run.usage),
    }
}

fn model_of(run: &RunSummary) -> String {
    run.model.clone().unwrap_or_else(|| "No model".into())
}

fn begin_of(run: &RunSummary) -> Timestamp {
    Timestamp::from_millisecond(run.started.timestamp_millis()).unwrap_or_default()
}
