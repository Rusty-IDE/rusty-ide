//! Puts changes together that come one after the other.

use std::{
    mem::take,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::Duration,
};

use tokio::{sync::Notify, time::sleep};

use super::{watch::Tell, Changed};

/// Programs often change many files at once. They are told together.
const A_MOMENT: Duration = Duration::from_millis(100);

/// What a watcher has told, and nobody has looked at yet. Cheap to share.
#[derive(Clone, Default)]
pub struct Heard(Arc<(Mutex<Changed>, Notify)>);

impl Heard {
    /// For the watcher.
    pub fn tell(&self) -> Tell {
        let heard = self.clone();
        Box::new(move |changed| {
            heard.waiting().add(changed);
            heard.0 .1.notify_one();
        })
    }

    /// All that changed since the last time. It waits for something, and nothing is lost when it is no longer waited for.
    pub async fn next(&self) -> Changed {
        while *self.waiting() == Changed::default() {
            self.0 .1.notified().await;
        }
        sleep(A_MOMENT).await;
        take(&mut *self.waiting())
    }

    fn waiting(&self) -> MutexGuard<'_, Changed> {
        self.0 .0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
