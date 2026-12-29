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

use super::Heard;

/// Something the agent waits for the user to answer. It is no longer needed when [`Request::is_open`] says so, for example
/// because the run was stopped. Dropping it means that there is no answer.
pub struct Request {
    /// What is asked.
    pub asked: Asked,
    answer: oneshot::Sender<Reply>,
}

/// What is asked.
pub enum Asked {
    /// Whether something may be done.
    Approval(ApprovalRequest),
    /// A question with answers to pick from.
    Question(Question),
}

enum Reply {
    Approval(Approval),
    Text(String),
}

impl Request {
    /// Whether somebody still waits.
    pub fn is_open(&self) -> bool {
        !self.answer.is_closed()
    }

    /// Allows it or not. Nothing happens when it is a question, or when nobody waits any more.
    pub fn decide(self, approval: Approval) {
        drop(self.answer.send(Reply::Approval(approval)));
    }

    /// Answers a question.
    pub fn say(self, text: String) {
        drop(self.answer.send(Reply::Text(text)));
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

    async fn asks(&self, asked: Asked, scope: &RunScope) -> Option<Reply> {
        let chat = self.reader(scope.conversation)?;
        let (answer, answered) = oneshot::channel();
        let request = Request { asked, answer };
        chat.send(Heard::Asked(request)).await.ok()?;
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
        match self.asks(Asked::Question(question), scope).await? {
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
        let asked = Asked::Approval(request.clone());
        let approval = match self.asks(asked, scope).await {
            Some(Reply::Approval(approval)) => approval,
            Some(Reply::Text(_)) | None => Approval::Refused(Some(Reason::new("nobody answered"))),
        };
        ApprovalAnswer {
            approval,
            by: AnsweredBy::User,
        }
    }
}
