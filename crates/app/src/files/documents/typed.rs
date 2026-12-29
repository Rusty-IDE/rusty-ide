//! What the user typed and nobody took yet. Only the newest text of an editor counts, so a slow disk fills no memory.

use std::{
    mem::take,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use tokio::sync::Notify;
use uuid::Uuid;

/// The newest text of each editor, until the worker takes it.
#[derive(Default)]
pub struct Typed {
    edits: Mutex<Vec<Edit>>,
    is_there: Notify,
}

impl Typed {
    pub fn put(&self, edit: Edit) {
        let mut edits = lock(&self.edits);
        edits.retain(|before| before.by != edit.by);
        edits.push(edit);
        self.is_there.notify_one();
    }

    pub fn take(&self) -> Vec<Edit> {
        take(&mut *lock(&self.edits))
    }

    /// Waits until there is something.
    pub async fn is_there(&self) {
        self.is_there.notified().await;
    }
}

/// A panic elsewhere leaves nothing half done here.
pub fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

pub struct Edit {
    pub text: Arc<str>,
    pub by: Uuid,
    /// The version the editor knew. The text is made from it.
    pub seen: u64,
}
