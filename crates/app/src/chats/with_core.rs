//! Lets the core work, and tells the chat what happens.

use std::sync::Arc;

use async_trait::async_trait;
use jiff::{tz::TimeZone, Timestamp, ZonedDateTime};
use rusty_core::{
    context::conversation::{AppSettings, ChatSummary},
    front_door::{Core, OpenChat, RunHandle, StartError},
    protocol::{ConversationId, Fact, RunEvent, RunOutcome, SavedEvent, Sequence, Update},
};
use serde::de::DeserializeOwned;
use serde_json::{json, Value};
use tokio::sync::mpsc::Sender;

use crate::{changes::CoreChanges, state::SharedState, Threads};

use super::{
    connected::ConnectedCore,
    fill, limit,
    recipe::{message, recipe},
    user::User,
    ChatId, Chats, Heard, Loaded, Message, Request, SavedChat, Steer, Transcript, Work,
};

/// How the mode of a chat, and its model, are called in its settings.
const MODE: &str = "mode";
const MODEL: &str = "chosen_model";

/// What a chat hears about its run.
pub enum News {
    /// Something happened.
    Update(Update),
    /// The user has to answer.
    Asked(Request),
    /// Auto mode answered for the user. This says what.
    AutoAnswered(String),
    /// What the chat works on now.
    Works(Work),
    /// The run could not start, for this reason.
    NotStarted(String),
    /// The limit that the chat waits for has started again.
    LimitOver,
    /// The run is over. This is the chat as it was saved, if it can be read.
    Over(RunOutcome, Option<Box<OpenChat>>),
}

/// The chats of one core.
pub struct CoreChats {
    core: ConnectedCore,
    user: Arc<User>,
    changes: CoreChanges,
    state: SharedState,
    threads: Threads,
}

impl CoreChats {
    /// `user` is the one the core asks.
    pub fn new(
        core: ConnectedCore,
        user: Arc<User>,
        changes: CoreChanges,
        state: SharedState,
        threads: Threads,
    ) -> Self {
        Self {
            core,
            user,
            changes,
            state,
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

    async fn load(&self, chat: ChatId) -> Result<Loaded, String> {
        let (core, changes) = (self.core.clone(), self.changes.clone());
        let saved = async move {
            let saved = core.chat(chat.into()).await.map_err(|e| e.to_string())?;
            changes.find(chat).await;
            Ok(Loaded {
                transcript: Transcript::saved(&saved.entries),
                mode: setting(&saved, MODE).unwrap_or_default(),
                model: setting(&saved, MODEL),
                fill: fill::last(&core, &saved).await,
                work: saved.into(),
            })
        };
        self.threads.run(saved).await
    }

    fn say(&self, said: Message, heard: Sender<Heard>) {
        self.user.reads(said.chat.into(), heard.clone());
        let (core, changes) = (self.core.clone(), self.changes.clone());
        let state = self.state.clone();
        self.threads.start(async move {
            if let Some(run) = working(&core, said.chat).await {
                if run.send(message(&said)).await.is_ok() {
                    return;
                }
                // It ended in this moment. The chat is free once it is over.
                run.outcome().await;
            }
            let chat = said.chat;
            changes.hide(chat);
            state.change(|state| {
                state.working.insert(chat);
            });
            follow(core, said, heard, &changes).await;
            state.change(|state| {
                state.working.remove(&chat);
            });
            changes.find(chat).await;
        });
    }

    fn steer(&self, chat: ChatId, how: Steer) {
        let core = self.core.clone();
        self.threads.start(async move {
            let Some(run) = working(&core, chat).await else {
                return;
            };
            // A run that ended in this moment needs no steering.
            let _ended = match how {
                Steer::Stop => {
                    run.cancel();
                    Ok(())
                }
                Steer::Pause => run.pause().await,
                Steer::GoOn => run.resume().await,
            };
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
async fn follow(core: ConnectedCore, said: Message, heard: Sender<Heard>, changes: &CoreChanges) {
    let nobody_looks = changes.nobody_looks().await;
    for provider in &said.crew.providers {
        core.connect(provider);
    }
    let started = core.start(recipe(&said, core.mcp.for_run())).await;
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
    remember(&core, &said).await;
    let mut is_new = true;
    while let Some(update) = run.next().await {
        is_new |= changes_work(&update);
        let is_saved = is_new && builds_input(&update);
        if heard.send(Heard(News::Update(update))).await.is_err() {
            run.cancel();
        }
        if is_saved {
            is_new = false;
            let chat = core.chat(said.chat.into()).await;
            // Without it the chat shows this a little later.
            if let Ok(chat) = chat {
                drop(heard.send(Heard(News::Works(chat.into()))).await);
            }
        }
    }
    let outcome = limit::with_end(run.outcome().await, &core, &said.crew.providers).await;
    let chat = core.chat(said.chat.into()).await.ok().map(Box::new);
    drop(heard.send(Heard(News::Over(outcome, chat))).await);
}

/// Whether the skill, the tasks, the workflow or the goal of a chat are different now.
fn changes_work(update: &Update) -> bool {
    let Update::Saved(SavedEvent { event, .. }) = update else {
        return false;
    };
    match event {
        RunEvent::GoalReviewed(_) => true,
        RunEvent::ToolFinished { facts, .. } => facts.iter().any(|fact| {
            matches!(
                fact,
                Fact::TasksSet { .. } | Fact::SkillOpened { .. } | Fact::WorkflowStepEnded(_)
            )
        }),
        _ => false,
    }
}

/// Before the model is asked, everything that happened until then is saved in the chat.
fn builds_input(update: &Update) -> bool {
    matches!(update, Update::Saved(saved) if matches!(saved.event, RunEvent::InputBuilt(_)))
}

/// The chat is opened in the same mode and with the same model again. The older app may have settings of its own there.
async fn remember(core: &Core, said: &Message) {
    let chat = said.chat.into();
    let Ok(open) = core.chat(chat).await else {
        return;
    };
    let settings = open.app_settings.map(|settings| settings.0);
    let settings = settings.filter(Value::is_object);
    let mut settings = settings.unwrap_or_else(|| json!({}));
    settings[MODE] = json!(said.wish.mode);
    settings[MODEL] = json!(said.crew.picked);
    // Otherwise the chat is opened in the usual mode, and the user sees that.
    drop(core.save_app_settings(chat, AppSettings(settings)).await);
}

fn setting<T: DeserializeOwned>(chat: &OpenChat, name: &str) -> Option<T> {
    let value = chat.app_settings.as_ref()?.0.get(name)?;
    serde_json::from_value(value.clone()).ok()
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
