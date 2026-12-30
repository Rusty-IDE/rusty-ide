//! The limit of a provider is reached, such as that of a subscription. The user can let the chat go on by itself when it
//! starts again.
//!
//! What waits is remembered with its time, so it also goes on after the app was started again. When the time passed while the app
//! was closed, the user is asked, because much may be different by then.
//!
//! Known weakness: a chat goes on by itself only while it is open.

use std::{mem::replace, time::Duration};

use jiff::{tz::TimeZone, SignedDuration, Timestamp, ZonedDateTime};
use rusty_core::{
    front_door::Core,
    models::Quota,
    protocol::{self, RunOutcome},
};
use serde::{Deserialize, Serialize};
use tokio::time::sleep;

use crate::{memory::Memory, models::Provider, notifications::Event};

use super::{Change, ChatId, Chats, Conversation, Heard, Item, News};

/// How long after the limit starts again the chat goes on. The clocks of a provider and of this computer are not the same.
const SPARE: SignedDuration = SignedDuration::from_secs(60);

/// How often the time is looked at. Counting alone would stand still while the computer sleeps.
const LOOK_EVERY: Duration = Duration::from_secs(20);

/// What is said to the agent then.
const CONTINUE: &str = "Continue.";

/// A limit that was reached.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limit {
    /// When it starts again.
    until: Timestamp,
    pub stage: Stage,
}

/// What the user wants to do about a [`Limit`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    /// Nothing yet.
    Reached,
    /// The chat goes on by itself then.
    Waits,
    /// It waited, and the time passed while the app was closed.
    Over,
}

/// A chat that goes on by itself, as it is remembered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Wait {
    pub chat: ChatId,
    /// When the limit starts again.
    pub until: Timestamp,
}

impl Limit {
    fn reached(outcome: &RunOutcome) -> Option<Self> {
        let RunOutcome::UsedUp {
            until: Some(until), ..
        } = outcome
        else {
            return None;
        };
        let stage = Stage::Reached;
        moment(*until).map(|until| Self { until, stage })
    }

    /// When the chat goes on, such as "at 14:06" or "on 2 Jan at 14:06".
    pub fn goes_on(&self) -> String {
        in_words(self.goes_on_at())
    }

    fn goes_on_at(&self) -> Timestamp {
        self.until.saturating_add(SPARE).unwrap_or(self.until)
    }
}

impl Conversation {
    /// The limit that ended the last run, until the user goes on or does not want to.
    pub fn limit(&self) -> Option<Limit> {
        self.limit
    }

    /// The run is over.
    pub(super) fn look_for_limit(&mut self, outcome: &RunOutcome) {
        self.limit = Limit::reached(outcome);
    }

    /// Goes on by itself when the limit starts again. The error is for the user: it is only forgotten when the app quits.
    pub fn wait_for_limit(&mut self) -> Result<(), String> {
        let Some(limit) = &mut self.limit else {
            return Ok(());
        };
        limit.stage = Stage::Waits;
        let (chat, until) = (self.id, limit.until);
        self.count_down();
        self.remember(Some(Wait { chat, until }))
    }

    /// The user goes on in another way, or does not want to. The error is for the user.
    pub fn forget_limit(&mut self) -> Result<(), String> {
        self.limit = None;
        self.remember(None)
    }

    /// Goes on now, without the wishes the user may have for a message of their own.
    pub fn go_on_after_limit(&mut self) -> Result<Vec<Change>, String> {
        let only_mode = self.wish.only_mode();
        let wish = replace(&mut self.wish, only_mode);
        let said = self.say(CONTINUE.into());
        self.wish = wish;
        said
    }

    /// The time has come. The user may have changed their mind in the meantime.
    pub(super) fn limit_is_over(&mut self) -> Vec<Change> {
        if !matches!(self.limit, Some(limit) if limit.stage == Stage::Waits) {
            return vec![];
        }
        match self.go_on_after_limit() {
            Ok(said) => {
                self.notify(Event::GoesOn);
                said
            }
            Err(why) => {
                self.notify(Event::Stopped);
                if let Some(limit) = &mut self.limit {
                    limit.stage = Stage::Over;
                }
                vec![self.transcript.add(Item::Problem(why))]
            }
        }
    }

    /// Waits again after the app was started again.
    pub(super) fn wait_as_before(&mut self) {
        let waits = self.memory.now().waits;
        let Some(wait) = waits.into_iter().find(|wait| wait.chat == self.id) else {
            return;
        };
        let mut limit = Limit {
            until: wait.until,
            stage: Stage::Waits,
        };
        if limit.goes_on_at() <= Timestamp::now() {
            limit.stage = Stage::Over;
        }
        self.limit = Some(limit);
        if limit.stage == Stage::Waits {
            self.count_down();
        }
    }

    fn count_down(&self) {
        let Some(limit) = self.limit else {
            return;
        };
        let (tell, at) = (self.tell.clone(), limit.goes_on_at());
        self.threads.start(async move {
            loop {
                let left = Duration::try_from(at - Timestamp::now()).unwrap_or_default();
                if left.is_zero() {
                    break;
                }
                tokio::select! {
                    () = sleep(left.min(LOOK_EVERY)) => {}
                    // The chat was closed.
                    () = tell.closed() => return,
                }
            }
            drop(tell.send(Heard(News::LimitOver)).await);
        });
    }

    fn remember(&self, wait: Option<Wait>) -> Result<(), String> {
        let chat = self.id;
        self.memory.change(Box::new(move |memory| {
            memory.waits.retain(|other| other.chat != chat);
            memory.waits.extend(wait);
        }))
    }
}

/// The chats of a project that wait for a limit. Only an open one goes on, so they are opened with the project.
pub async fn waiting(chats: &dyn Chats, memory: &Memory) -> Vec<ChatId> {
    if memory.waits.is_empty() {
        return Vec::new();
    }
    // The user hears elsewhere that the chats cannot be read.
    let saved = chats.list().await.unwrap_or_default();
    let mut waiting: Vec<_> = memory.waits.iter().map(|wait| wait.chat).collect();
    waiting.retain(|chat| saved.iter().any(|saved| saved.id == *chat));
    waiting
}

/// Some providers do not say with the error when the limit starts again. Then their quota is asked.
pub(super) async fn with_end(
    outcome: RunOutcome,
    core: &Core,
    providers: &[Provider],
) -> RunOutcome {
    let RunOutcome::UsedUp { why, until: None } = outcome else {
        return outcome;
    };
    let mut until = None;
    for provider in providers {
        let (name, credential) = (provider.integration(), provider.credential());
        if let Ok(Some(quota)) = core.quota(&name, &credential).await {
            until = until.max(starts_again(&quota));
        }
    }
    RunOutcome::UsedUp { why, until }
}

/// When nothing of it is used up any more.
fn starts_again(quota: &Quota) -> Option<protocol::Timestamp> {
    let limits = quota.limits.iter();
    let used_up = limits.filter(|limit| limit.used_percent.is_some_and(|used| used >= 100.));
    used_up.filter_map(|limit| limit.resets_at).max()
}

/// What the user reads in the chat about it.
pub(super) fn told(why: &str, until: Option<protocol::Timestamp>) -> String {
    let mut text = why.to_owned();
    if let Some(first) = text.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    match until.and_then(moment) {
        Some(until) => format!("{text}. It starts again {}.", in_words(until)),
        None => format!("{text}. It does not say when it starts again."),
    }
}

fn moment(then: protocol::Timestamp) -> Option<Timestamp> {
    Timestamp::from_second(then.timestamp()).ok()
}

/// The time when it is today, and otherwise the day too.
fn in_words(then: Timestamp) -> String {
    let then = then.to_zoned_datetime(TimeZone::system());
    let is_today = then.date() == ZonedDateTime::now().date();
    let format = if is_today {
        "at %H:%M"
    } else {
        "on %-d %b at %H:%M"
    };
    then.strftime(format).to_string()
}

#[cfg(test)]
mod tests {
    use rusty_core::models::QuotaLimit;

    use super::*;

    #[test]
    fn the_last_limit_that_is_used_up_counts() {
        let limit = |used, day| QuotaLimit {
            used_percent: Some(used),
            resets_at: Some(format!("2027-01-0{day}T10:00:00Z").parse().unwrap()),
            ..QuotaLimit::default()
        };
        let quota = |limits| Quota {
            subscription: None,
            limits,
        };
        let all = quota(vec![limit(100., 2), limit(104., 3), limit(99., 7)]);
        assert_eq!(starts_again(&all), limit(0., 3).resets_at);
        assert_eq!(starts_again(&quota(vec![limit(20., 2)])), None);
    }

    #[test]
    fn a_limit_of_another_day_is_told_with_the_day() {
        let now = protocol::Timestamp::from_timestamp(Timestamp::now().as_second(), 0).unwrap();
        let today = told("the limit is reached", Some(now));
        assert!(
            today.starts_with("The limit is reached. It starts again at "),
            "{today}"
        );
        let later = Some("2031-03-05T12:00:00Z".parse().unwrap());
        assert!(told("a", later).contains("on 5 Mar at "));
        assert_eq!(told("a", None), "A. It does not say when it starts again.");
    }
}
