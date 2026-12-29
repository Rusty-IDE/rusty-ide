//! What is done and checked when the app starts.
//!
//! # What it does
//! Runs a list of [`Step`]s while the window is already open, and tells how far they are. `steps.rs` has the list.
//!
//! # State it owns
//! How far each step is.
//!
//! # Why it is built this way
//! No step can hold up the app: they run at the same time, each has a time limit, and one that fails only shows why. The user
//! can try again, which runs only what failed.
//!
//! # Known weaknesses
//! - Steps have no order. Today none needs another one.
//! - A step that waits for the system, such as a question of the Keychain, cannot be ended. It is only no longer waited for.

pub mod steps;

use std::{sync::Arc, time::Duration};

use async_trait::async_trait;
use tokio::{sync::watch, time::timeout};

use crate::Threads;

/// One thing to do or to check when the app starts.
#[async_trait]
pub trait Step: Send + Sync {
    /// What it is about, in a word or two for the user, such as "Key store".
    fn name(&self) -> &'static str;

    /// How long it may take.
    fn limit(&self) -> Duration;

    /// Does it. The error is for the user. It can run again after it failed.
    async fn run(&self) -> Result<(), String>;
}

/// How far a step is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Progress {
    /// The name of the step.
    pub step: &'static str,
    pub state: State,
}

/// See [`Progress`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    Waiting,
    Working,
    Done,
    /// It did not work, for this reason.
    Failed(String),
}

/// See the module.
pub struct Startup {
    steps: Vec<Arc<dyn Step>>,
    progress: Arc<watch::Sender<Vec<Progress>>>,
    threads: Threads,
}

impl Startup {
    /// With these steps, of which none has begun.
    pub fn new(steps: Vec<Arc<dyn Step>>, threads: Threads) -> Self {
        let waiting = steps.iter().map(|step| Progress {
            step: step.name(),
            state: State::Waiting,
        });
        Self {
            progress: Arc::new(watch::Sender::new(waiting.collect())),
            steps,
            threads,
        }
    }

    /// Tells how far each step is.
    pub fn progress(&self) -> watch::Receiver<Vec<Progress>> {
        self.progress.subscribe()
    }

    /// Runs every step that has not begun, or that failed.
    pub fn run(&self) {
        for (place, step) in self.steps.iter().enumerate() {
            let state = self.progress.borrow()[place].state.clone();
            if matches!(state, State::Working | State::Done) {
                continue;
            }
            tell(&self.progress, place, State::Working);
            let (step, progress) = (step.clone(), self.progress.clone());
            let threads = self.threads.clone();
            self.threads.start(async move {
                let state = finish(step, &threads).await;
                tell(&progress, place, state);
            });
        }
    }
}

fn tell(progress: &watch::Sender<Vec<Progress>>, place: usize, state: State) {
    progress.send_modify(|all| all[place].state = state);
}

async fn finish(step: Arc<dyn Step>, threads: &Threads) -> State {
    let limit = step.limit();
    // On its own, so that a bug in a step shows as its failure.
    let mut work = threads.start(async move { step.run().await });
    match timeout(limit, &mut work).await {
        Ok(Ok(Ok(()))) => State::Done,
        Ok(Ok(Err(why))) => State::Failed(why),
        Ok(Err(broke)) => State::Failed(format!("This is a mistake in Rusty: {broke}")),
        Err(_) => {
            work.abort();
            State::Failed(format!(
                "There was no answer for {} seconds.",
                limit.as_secs()
            ))
        }
    }
}
