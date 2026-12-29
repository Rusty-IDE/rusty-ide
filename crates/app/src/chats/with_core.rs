//! Lets the core work, and tells the chat what happens.

use std::sync::Arc;

use async_trait::async_trait;
use jiff::{tz::TimeZone, Timestamp, ZonedDateTime};
use rusty_core::{
    context::conversation::ChatSummary,
    front_door::{Core, RunHandle, StartError},
    protocol::{
        CheckName, ConversationId, MessagePart, ModelChoice, ModelName, ModelRef, RunOutcome,
        SavedEntry, Sequence, Update, UserMessage,
    },
    recipe::{Recipe, RecipeBuilder, WantedTools},
};
use tokio::sync::mpsc::Sender;

use crate::{changes::CoreChanges, Threads};

use super::{user::User, ChatId, Chats, Heard, Message, Request, SavedChat, Transcript};

/// What must be true before the agent may say that it is done.
const FINISH_CHECKS: [&str; 4] = [
    "no_failed_check",
    "cases_closed",
    "tasks_done",
    "tasks_not_dropped",
];

/// What a chat hears about its run.
pub enum News {
    /// Something happened.
    Update(Update),
    /// The user has to answer.
    Asked(Request),
    /// The run could not start, for this reason.
    NotStarted(String),
    /// The run is over. The entries are the whole chat as it was saved.
    Over(RunOutcome, Vec<SavedEntry>),
}

/// The chats of one core.
pub struct CoreChats {
    core: Core,
    user: Arc<User>,
    changes: CoreChanges,
    threads: Threads,
}

impl CoreChats {
    /// `user` is the one the core asks.
    pub fn new(core: Core, user: Arc<User>, changes: CoreChanges, threads: Threads) -> Self {
        Self {
            core,
            user,
            changes,
            threads,
        }
    }
}

#[async_trait]
impl Chats for CoreChats {
    async fn list(&self) -> Result<Vec<SavedChat>, String> {
        let core = self.core.clone();
        let list = async move { core.chats().await.map_err(|e| e.to_string()) };
        let list = self.threads.run(list).await?;
        Ok(list.into_iter().map(in_list).collect())
    }

    async fn load(&self, chat: ChatId) -> Result<Transcript, String> {
        let (core, changes) = (self.core.clone(), self.changes.clone());
        let saved = async move {
            let saved = core.chat(chat.into()).await.map_err(|e| e.to_string())?;
            changes.find(chat).await;
            Ok(Transcript::saved(&saved.entries))
        };
        self.threads.run(saved).await
    }

    fn say(&self, said: Message, heard: Sender<Heard>) {
        self.user.reads(said.chat.into(), heard.clone());
        let (core, changes) = (self.core.clone(), self.changes.clone());
        self.threads.start(async move {
            if let Some(run) = working(&core, said.chat).await {
                if run.send(message(&said.text)).await.is_ok() {
                    return;
                }
                // It ended in this moment. The chat is free once it is over.
                run.outcome().await;
            }
            let chat = said.chat;
            changes.hide(chat);
            follow(core, said, heard, &changes).await;
            changes.find(chat).await;
        });
    }

    fn stop(&self, chat: ChatId) {
        let core = self.core.clone();
        self.threads.start(async move {
            if let Some(run) = working(&core, chat).await {
                run.cancel();
            }
        });
    }
}

impl From<ChatId> for ConversationId {
    fn from(chat: ChatId) -> Self {
        Self(chat.0)
    }
}

fn in_list(chat: ChatSummary) -> SavedChat {
    let title = chat.title.lines().next().unwrap_or("Chat");
    SavedChat {
        id: ChatId(chat.conversation.0),
        title: title.into(),
        used: short(chat.last_used.timestamp(), &ZonedDateTime::now()),
        messages: chat.messages,
    }
}

/// The time when it was today, and otherwise the day.
fn short(seconds: i64, now: &ZonedDateTime) -> String {
    let then = Timestamp::from_second(seconds).unwrap_or_default();
    let then = then.to_zoned_datetime(TimeZone::system());
    let today = then.date() == now.date();
    then.strftime(if today { "%H:%M" } else { "%-d %b" })
        .to_string()
}

/// The run that works in a chat, only to steer it.
async fn working(core: &Core, chat: ChatId) -> Option<RunHandle> {
    let after_everything = Sequence(i64::MAX as u64);
    let run = core.active_run(chat.into(), after_everything).await;
    run.ok().flatten()
}

/// Starts a run and tells the chat about it until it ends. The run stops when the chat is gone.
async fn follow(core: Core, said: Message, heard: Sender<Heard>, changes: &CoreChanges) {
    let nobody_looks = changes.nobody_looks().await;
    let started = core.start(recipe(&said)).await;
    drop(nobody_looks);
    let mut run = match started {
        Ok(run) => run,
        Err(problem) => {
            // When the chat is gone, nobody wants to know.
            drop(
                heard
                    .send(Heard(News::NotStarted(explained(problem))))
                    .await,
            );
            return;
        }
    };
    while let Some(update) = run.next().await {
        if heard.send(Heard(News::Update(update))).await.is_err() {
            run.cancel();
        }
    }
    let outcome = run.outcome().await;
    let chat = core.chat(said.chat.into()).await;
    let entries = chat.map(|chat| chat.entries).unwrap_or_default();
    drop(heard.send(Heard(News::Over(outcome, entries))).await);
}

fn recipe(said: &Message) -> Recipe {
    let model = ModelChoice::One(ModelRef {
        integration: said.provider.integration(),
        model: ModelName(said.model.clone()),
        credential: said.provider.credential(),
        effort: None,
    });
    let checks = FINISH_CHECKS.map(|name| CheckName(name.into()));
    RecipeBuilder::new(
        said.chat.into(),
        message(&said.text),
        model,
        WantedTools::Usual,
    )
    .finish_checks(checks.into())
    .build()
}

fn message(text: &str) -> UserMessage {
    UserMessage {
        parts: vec![MessagePart::Text(text.into())],
    }
}

/// Why a run did not start, for the user.
fn explained(problem: StartError) -> String {
    match problem {
        StartError::Rejected(rejection) => {
            let reasons = rejection.reasons.into_iter().map(|why| why.0);
            reasons.collect::<Vec<_>>().join("\n")
        }
        StartError::ConversationInUse { .. } => "Another window works in this chat.".into(),
        StartError::Unavailable(why) => why.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chat_of_today_shows_the_time_and_an_older_one_the_day() {
        let now: Timestamp = "2026-12-29T18:00:00Z".parse().unwrap();
        let local = now.to_zoned_datetime(TimeZone::system());
        let now = now.as_second();
        let time = local.strftime("%H:%M").to_string();
        assert_eq!(short(now, &local), time);
        assert_eq!(short(now - 90 * 24 * 60 * 60, &local), "30 Sep");
    }
}
