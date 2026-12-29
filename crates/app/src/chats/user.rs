//! Asks the user on behalf of the core.

use std::{
    collections::HashMap,
    sync::{Mutex, PoisonError},
};

use async_trait::async_trait;
use rusty_core::protocol::{
    Answer, AnsweredBy, Approval, ApprovalAnswer, ApprovalRequest, AskUser, ConversationId, Host,
    Question, Reason, RunScope,
};
use tokio::sync::{mpsc::Sender, oneshot};

use super::{Ask, Heard, News};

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
#[derive(Default)]
pub struct User {
    chats: Mutex<HashMap<ConversationId, Sender<Heard>>>,
}

impl User {
    /// Shows questions about this chat there from now on.
    pub fn reads(&self, chat: ConversationId, there: Sender<Heard>) {
        let mut chats = self.chats.lock().unwrap_or_else(PoisonError::into_inner);
        chats.insert(chat, there);
    }

    fn reader(&self, chat: ConversationId) -> Option<Sender<Heard>> {
        let chats = self.chats.lock().unwrap_or_else(PoisonError::into_inner);
        chats.get(&chat).cloned()
    }

    async fn asks(&self, ask: Ask, scope: &RunScope) -> Option<Reply> {
        let chat = self.reader(scope.conversation)?;
        let (answer, answered) = oneshot::channel();
        let request = Request { ask, answer };
        chat.send(Heard(News::Asked(request))).await.ok()?;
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
        match self.asks(Ask::question(question), scope).await? {
            Reply::Text(text) => Some(Answer {
                text,
                by: AnsweredBy::User,
            }),
            Reply::Approval(_) => None,
        }
    }
}

#[async_trait]
impl Host for User {
    async fn approve(&self, request: &ApprovalRequest, scope: &RunScope) -> ApprovalAnswer {
        let approval = match self.asks(Ask::approval(request), scope).await {
            Some(Reply::Approval(approval)) => approval,
            // The user wrote what is wrong.
            Some(Reply::Text(why)) => Approval::Refused(Some(Reason(why))),
            None => Approval::Refused(Some(Reason::new("nobody answered"))),
        };
        ApprovalAnswer {
            approval,
            by: AnsweredBy::User,
        }
    }
}
