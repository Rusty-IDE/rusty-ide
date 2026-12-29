//! Asks the user on behalf of the core, or lets Auto mode answer.

use std::{
    collections::HashMap,
    future::pending,
    sync::{Arc, Mutex, PoisonError},
};

use async_trait::async_trait;
use rusty_core::protocol::{
    Answer, AnsweredBy, Approval, ApprovalAnswer, ApprovalRequest, AskUser, ConversationId, Host,
    Question, Reason, RunScope,
};
use tokio::sync::{mpsc::Sender, oneshot};

use crate::{saved::Saved, settings::Settings};

use super::{auto_mode::AutoAnswer, Ask, Heard, News};

/// Something the agent waits for the user to answer. It is no longer needed when [`Request::is_open`] says so, for example
/// because the run was stopped. Dropping it means that there is no answer.
pub struct Request {
    ask: Ask,
    answer: oneshot::Sender<Reply>,
}

/// What the user answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reply {
    Approval(Approval),
    Text(String),
}

impl Request {
    /// What to show.
    pub fn ask(&self) -> &Ask {
        &self.ask
    }

    /// Whether somebody still waits.
    pub(crate) fn is_open(&self) -> bool {
        !self.answer.is_closed()
    }

    /// Answers it. Nothing happens when nobody waits any more.
    pub(crate) fn answer(self, reply: Reply) {
        drop(self.answer.send(reply));
    }
}

/// The user, who reads the chats.
pub struct User {
    settings: Arc<dyn Saved<Settings>>,
    chats: Mutex<HashMap<ConversationId, Sender<Heard>>>,
}

impl User {
    /// Nobody reads a chat yet. The settings say whether Auto mode is on.
    pub fn new(settings: Arc<dyn Saved<Settings>>) -> Self {
        Self {
            settings,
            chats: Mutex::default(),
        }
    }

    /// Shows questions about this chat there from now on.
    pub fn reads(&self, chat: ConversationId, there: Sender<Heard>) {
        let mut chats = self.chats.lock().unwrap_or_else(PoisonError::into_inner);
        chats.insert(chat, there);
    }

    fn reader(&self, chat: ConversationId) -> Option<Sender<Heard>> {
        let chats = self.chats.lock().unwrap_or_else(PoisonError::into_inner);
        chats.get(&chat).cloned()
    }

    /// The answer of the user, or of Auto mode when it has one. Turning Auto mode on also answers what already waits.
    async fn answers(
        &self,
        ask: Ask,
        auto: Option<AutoAnswer>,
        scope: &RunScope,
    ) -> Option<(Reply, AnsweredBy)> {
        let chat = self.reader(scope.conversation);
        tokio::select! {
            biased;
            () = self.auto_mode_is_on(), if auto.is_some() => {}
            reply = Self::asks(ask, chat.as_ref(), scope) => return Some((reply?, AnsweredBy::User)),
        }
        let auto = auto?;
        if let Some(chat) = chat {
            // It counts too when nobody looks.
            drop(chat.send(Heard(News::AutoAnswered(auto.note))).await);
        }
        Some((auto.reply, AnsweredBy::AutoMode))
    }

    /// Waits until it is.
    async fn auto_mode_is_on(&self) {
        let mut settings = self.settings.changes();
        if settings.wait_for(|now| now.auto_mode).await.is_err() {
            // The app quits, so nobody turns it on any more.
            pending().await
        }
    }

    async fn asks(ask: Ask, chat: Option<&Sender<Heard>>, scope: &RunScope) -> Option<Reply> {
        let (answer, answered) = oneshot::channel();
        let request = Request { ask, answer };
        chat?.send(Heard(News::Asked(request))).await.ok()?;
        tokio::select! {
            reply = answered => reply.ok(),
            () = scope.cancel.cancelled() => None,
        }
    }
}

#[async_trait]
impl AskUser for User {
    fn can_answer(&self) -> bool {
        true
    }

    async fn ask(&self, question: Question, scope: &RunScope) -> Option<Answer> {
        let auto = AutoAnswer::question(&question);
        let answer = self.answers(Ask::question(question), Some(auto), scope);
        match answer.await? {
            (Reply::Text(text), by) => Some(Answer { text, by }),
            (Reply::Approval(_), _) => None,
        }
    }
}

#[async_trait]
impl Host for User {
    async fn approve(&self, request: &ApprovalRequest, scope: &RunScope) -> ApprovalAnswer {
        let auto = AutoAnswer::approval(request);
        let answer = self.answers(Ask::approval(request), auto, scope).await;
        let nobody = || Reply::Approval(Approval::Refused(Some(Reason::new("nobody answered"))));
        let (reply, by) = answer.unwrap_or_else(|| (nobody(), AnsweredBy::User));
        let approval = match reply {
            Reply::Approval(approval) => approval,
            // The user wrote what is wrong.
            Reply::Text(why) => Approval::Refused(Some(Reason(why))),
        };
        ApprovalAnswer { approval, by }
    }
}
