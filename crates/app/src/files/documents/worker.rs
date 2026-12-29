//! A file that is open for editing.
//!
//! # What it does
//! Saves by itself what the user types, a moment after the last key. It never overwrites what someone else wrote meanwhile, such
//! as the agent: then it stops saving, and the user decides.
//!
//! # Why it is built this way
//! One [`Worker`] does everything for a file, one thing after the other. So a save never meets a read of the same file, and
//! typing never waits for the disk. Only the newest text is kept for it, so a slow disk fills no memory.

use std::{future::pending, path::PathBuf, sync::Arc, time::Duration};

use tokio::{
    sync::{mpsc, watch},
    time::{sleep_until, Instant},
};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::files::{Files, NotSaved};

use super::{
    editing::{Document, Order, Shown, State},
    typed::{Edit, Typed},
};

/// How long the user stops typing before it is saved.
const PAUSE: Duration = Duration::from_millis(500);

/// How many orders may wait for the disk.
const WAITING_ORDERS: usize = 16;

/// See the module.
pub(super) struct Worker {
    path: PathBuf,
    files: Arc<dyn Files>,
    typed: Arc<Typed>,
    orders: mpsc::Receiver<Order>,
    shown: watch::Sender<Shown>,
    /// What the file holds, as far as the user knows. `None` when it is not there.
    disk: Option<Arc<str>>,
    /// The version before the changes of the editor that made the last one.
    before: u64,
    save_at: Option<Instant>,
}

impl Worker {
    /// The worker has to run for anything to happen.
    pub fn new(path: PathBuf, files: Arc<dyn Files>) -> (Document, Self) {
        let (orders, ordered) = mpsc::channel(WAITING_ORDERS);
        let typed = Arc::new(Typed::default());
        let (shows, shown) = watch::channel(Shown {
            text: "".into(),
            state: State::Reading,
            version: 0,
            by: None,
        });
        let worker = Self {
            path,
            files,
            typed: typed.clone(),
            orders: ordered,
            shown: shows,
            disk: None,
            before: 0,
            save_at: None,
        };
        let document = Document {
            typed,
            orders,
            shown,
        };
        (document, worker)
    }

    /// Works until the last editor is closed or the app ends. Everything that was typed before is saved then.
    pub async fn run(mut self, end: CancellationToken) {
        self.look().await;
        loop {
            let save_at = self.save_at;
            let pause = async {
                match save_at {
                    Some(then) => sleep_until(then).await,
                    None => pending().await,
                }
            };
            tokio::select! {
                biased;
                order = self.orders.recv() => match order {
                    Some(order) => self.follow(order).await,
                    None => break,
                },
                () = self.typed.is_there() => self.take_typed(),
                () = end.cancelled() => break,
                () = pause => self.save().await,
            }
        }
        self.take_typed();
        self.save().await;
    }

    async fn follow(&mut self, order: Order) {
        self.take_typed();
        match order {
            Order::Save => self.save().await,
            Order::Look => self.look().await,
            Order::KeepMine => self.keep_mine().await,
            Order::TakeOther => {
                self.set(State::Saved);
                self.disk = None;
                self.look().await;
            }
            Order::Settle(answer) => {
                self.save().await;
                // Whoever asked may not wait any more.
                answer.send(!self.is_unsaved()).ok();
            }
        }
    }

    fn take_typed(&mut self) {
        for edit in self.typed.take() {
            self.edit(edit);
        }
    }

    fn edit(&mut self, edit: Edit) {
        let now = self.shown.borrow().clone();
        let can_change = !matches!(
            now.state,
            State::Reading | State::ReadOnly(_) | State::NotShown(_)
        );
        if now.text == edit.text || !can_change {
            return;
        }
        let is_same_editor = now.by == Some(edit.by);
        let known = if is_same_editor {
            self.before
        } else {
            now.version
        };
        if edit.seen < known {
            // The text changed in the moment in which the user typed. The editor may show either, so it gets this one again.
            self.show(edit.text, None);
            self.set(State::Conflict);
            return;
        }
        if !is_same_editor {
            self.before = now.version;
        }
        self.show(edit.text, Some(edit.by));
        if now.state != State::Conflict {
            self.set(State::Waits);
            self.save_at = Some(Instant::now() + PAUSE);
        }
    }

    async fn save(&mut self) {
        self.save_at = None;
        if !matches!(self.state(), State::Waits | State::Failed(_)) {
            return;
        }
        let text = self.shown.borrow().text.clone();
        let (file, known) = (self.path.clone(), self.disk.clone());
        let state = match self.files.save(file, text.clone(), known).await {
            Ok(()) => {
                self.disk = Some(text);
                State::Saved
            }
            Err(NotSaved::Changed) => State::Conflict,
            Err(NotSaved::Failed(why)) => State::Failed(why),
        };
        self.set(state);
    }

    /// Reads the file again.
    async fn look(&mut self) {
        let read = self.files.read(self.path.clone()).await;
        let mine = self.shown.borrow().text.clone();
        let file = match read {
            Ok(file) => file,
            // What the user typed is more important than why. Saving it will tell.
            Err(_) if self.is_unsaved() => return,
            Err(why) => {
                self.disk = None;
                return self.set(State::NotShown(why));
            }
        };
        if self.is_unsaved() && *mine != *file.text {
            if self.disk.as_deref() != Some(file.text.as_str()) {
                self.save_at = None;
                self.set(State::Conflict);
            }
            return;
        }
        let text: Arc<str> = file.text.into();
        self.disk = Some(text.clone());
        self.save_at = None;
        if text != mine {
            self.show(text, None);
        }
        self.set(file.read_only.map_or(State::Saved, State::ReadOnly));
    }

    async fn keep_mine(&mut self) {
        if self.state() != State::Conflict {
            return;
        }
        // The user knows now that this is lost.
        let read = self.files.read(self.path.clone()).await;
        self.disk = read.ok().map(|file| file.text.into());
        self.set(State::Waits);
        self.save().await;
    }

    fn is_unsaved(&self) -> bool {
        let state = self.state();
        matches!(state, State::Waits | State::Conflict | State::Failed(_))
    }

    fn state(&self) -> State {
        self.shown.borrow().state.clone()
    }

    fn set(&self, state: State) {
        self.shown.send_if_modified(|shown| {
            let is_new = shown.state != state;
            shown.state = state;
            is_new
        });
    }

    fn show(&self, text: Arc<str>, by: Option<Uuid>) {
        self.shown.send_modify(|shown| {
            shown.text = text;
            shown.version += 1;
            shown.by = by;
        });
    }
}
