//! Lets the agent work, and tells its chat what happens.

use rusty_core::{
    front_door::{Core, RunHandle, StartError},
    protocol::{
        CheckName, ConversationId, MessagePart, ModelChoice, ModelName, ModelRef, RunOutcome,
        SavedEntry, Sequence, Update, UserMessage,
    },
    recipe::{Recipe, RecipeBuilder, WantedTools},
};
use tokio::sync::mpsc::Sender;

use super::{Project, Provider, Request};

/// What must be true before the agent may say that it is done.
const FINISH_CHECKS: [&str; 4] = [
    "no_failed_check",
    "cases_closed",
    "tasks_done",
    "tasks_not_dropped",
];

/// What a chat hears about its run.
pub enum Heard {
    /// Something happened.
    Update(Update),
    /// The user has to answer.
    Asked(Request),
    /// The run could not start, for this reason.
    NotStarted(String),
    /// The run is over. The entries are the whole chat as it was saved.
    Over(RunOutcome, Vec<SavedEntry>),
}

/// A message, and who answers it.
pub struct Work {
    /// The chat it belongs to. A new one is a new chat.
    pub chat: ConversationId,
    /// What the user wrote.
    pub text: String,
    /// The provider.
    pub provider: &'static Provider,
    /// The model, as the provider names it.
    pub model: String,
}

impl Project {
    /// Gives the message to the run that works in the chat, or starts one. The chat hears the rest in `heard`.
    pub fn say(&self, work: Work, heard: Sender<Heard>) {
        self.user.reads(work.chat, heard.clone());
        let core = self.core.clone();
        self.threads.spawn(async move {
            if let Some(run) = working(&core, work.chat).await {
                if run.send(message(&work.text)).await.is_ok() {
                    return;
                }
                // It ended in this moment. The chat is free once it is over.
                run.outcome().await;
            }
            follow(core, work, heard).await;
        });
    }

    /// Stops the run that works in a chat. Its end comes a little later.
    pub fn stop(&self, chat: ConversationId) {
        let core = self.core.clone();
        self.threads.spawn(async move {
            if let Some(run) = working(&core, chat).await {
                run.cancel();
            }
        });
    }
}

/// The run that works in a chat, only to steer it.
async fn working(core: &Core, chat: ConversationId) -> Option<RunHandle> {
    let after_everything = Sequence(i64::MAX as u64);
    let run = core.active_run(chat, after_everything).await;
    run.ok().flatten()
}

/// Starts a run and tells the chat about it until it ends. The run stops when the chat is gone.
async fn follow(core: Core, work: Work, heard: Sender<Heard>) {
    let mut run = match core.start(recipe(&work)).await {
        Ok(run) => run,
        Err(problem) => {
            // When the chat is gone, nobody wants to know.
            drop(heard.send(Heard::NotStarted(explained(problem))).await);
            return;
        }
    };
    while let Some(update) = run.next().await {
        if heard.send(Heard::Update(update)).await.is_err() {
            run.cancel();
        }
    }
    let outcome = run.outcome().await;
    let chat = core.chat(work.chat).await;
    let entries = chat.map(|chat| chat.entries).unwrap_or_default();
    drop(heard.send(Heard::Over(outcome, entries)).await);
}

fn recipe(work: &Work) -> Recipe {
    let model = ModelChoice::One(ModelRef {
        integration: work.provider.integration(),
        model: ModelName(work.model.clone()),
        credential: work.provider.credential(),
        effort: None,
    });
    let checks = FINISH_CHECKS.map(|name| CheckName(name.into()));
    RecipeBuilder::new(work.chat, message(&work.text), model, WantedTools::Usual)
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
