//! How full the conversation is, as the model sees it.

use rusty_core::{
    front_door::{Core, OpenChat},
    protocol::{BuildReport, RunEvent, Sequence},
};

use super::Conversation;

/// See the module. It is as old as the last time the model was asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fill {
    /// What the model read, in tokens.
    pub used: u64,
    /// How much it accepts at once.
    pub window: u64,
}

impl Fill {
    /// `None` for a run from before the core said how much the model accepts.
    pub(super) fn of(report: &BuildReport) -> Option<Self> {
        let (used, window) = (report.total.0, report.window.0);
        (window > 0).then_some(Self { used, window })
    }

    /// How full it is, from 0 to 100.
    pub fn percent(self) -> u64 {
        (self.used * 100 / self.window).min(100)
    }

    /// How much there is place for.
    pub fn left(self) -> u64 {
        self.window.saturating_sub(self.used)
    }
}

impl Conversation {
    /// How full the conversation was when the model was asked last. `None` until then.
    pub fn fill(&self) -> Option<Fill> {
        self.fill
    }
}

/// What the last run of a saved chat said.
pub(super) async fn last(core: &Core, chat: &OpenChat) -> Option<Fill> {
    let run = chat.entries.iter().rev().find_map(|entry| entry.run)?;
    // Without it, the bar comes with the next message.
    let events = core.events(run, Sequence(0)).await.ok()?;
    events.iter().rev().find_map(|saved| match &saved.event {
        RunEvent::InputBuilt(report) => Fill::of(report),
        _ => None,
    })
}
