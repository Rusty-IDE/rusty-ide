//! A file in an editor.

use std::sync::{Arc, Mutex};

use tokio::sync::{mpsc, oneshot, watch};
use uuid::Uuid;

use super::typed::{lock, Edit, Typed};

/// What to show of the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown {
    pub text: Arc<str>,
    pub state: State,
    /// Grows with every change of the text.
    pub(super) version: u64,
    /// The editor in which it was changed last. `None` when it was changed elsewhere.
    pub(super) by: Option<Uuid>,
}

/// How the file is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    /// It is read for the first time.
    Reading,
    /// The disk holds the same.
    Saved,
    /// It is saved in a moment.
    Waits,
    /// Someone else changed the file, too. Nothing is saved until the user decides.
    Conflict,
    /// It is not saved, for this reason. This is tried again after the next key.
    Failed(String),
    /// The user can only read it, for this reason.
    ReadOnly(&'static str),
    /// It cannot be shown, for this reason.
    NotShown(String),
}

/// A file in one editor. Another editor with the same file shows the same. The file is closed when the last one is dropped, and
/// saved before.
pub struct Editing {
    id: Uuid,
    seen: Mutex<Seen>,
    document: Arc<Document>,
}

/// What an editor has.
#[derive(Default)]
struct Seen {
    /// The last version of the document it took.
    version: u64,
    text: Arc<str>,
}

impl Editing {
    pub(super) fn new(document: Arc<Document>) -> Self {
        Self {
            id: Uuid::new_v4(),
            seen: Mutex::default(),
            document,
        }
    }

    /// Tells about every change.
    pub fn shown(&self) -> watch::Receiver<Shown> {
        self.document.shown.clone()
    }

    /// The text to put into the editor, when it was changed anywhere else.
    pub fn news(&self) -> Option<Arc<str>> {
        let shown = self.document.shown.borrow();
        let mut seen = lock(&self.seen);
        let is_new = shown.version > seen.version && shown.by != Some(self.id);
        seen.version = shown.version;
        if !is_new {
            return None;
        }
        seen.text = shown.text.clone();
        Some(shown.text.clone())
    }

    /// The text in this editor changed. This is all of it. An editor may also tell when it only took the news.
    pub fn edit(&self, text: &str) {
        let mut seen = lock(&self.seen);
        if *seen.text == *text {
            return;
        }
        seen.text = text.into();
        self.document.typed.put(Edit {
            text: seen.text.clone(),
            by: self.id,
            seen: seen.version,
        });
    }

    /// Saves now, without a pause.
    pub fn save(&self) {
        self.document.tell(Order::Save);
    }

    /// Looks whether someone else changed the file.
    pub fn look(&self) {
        self.document.tell(Order::Look);
    }

    /// Ends a conflict: the text of the user goes into the file.
    pub fn keep_mine(&self) {
        self.document.tell(Order::KeepMine);
    }

    /// Ends a conflict: the user gets the text of the file.
    pub fn take_other(&self) {
        self.document.tell(Order::TakeOther);
    }
}

/// See the module. This is the side of the editors.
pub(super) struct Document {
    pub typed: Arc<Typed>,
    pub orders: mpsc::Sender<Order>,
    pub shown: watch::Receiver<Shown>,
}

pub(super) enum Order {
    Save,
    Look,
    KeepMine,
    TakeOther,
    /// Saves now, and answers whether everything is saved.
    Settle(oneshot::Sender<bool>),
}

impl Document {
    /// When too many wait already, one more of the same makes no difference.
    pub fn tell(&self, order: Order) {
        drop(self.orders.try_send(order));
    }

    /// Saves now. Whether everything is saved then.
    pub async fn settle(&self) -> bool {
        let (answer, answered) = oneshot::channel();
        let told = self.orders.send(Order::Settle(answer)).await;
        told.is_ok() && answered.await == Ok(true)
    }
}
