//! Work in the background.
//!
//! # What it does
//! Runs every [`Process`], looks after it, and tells how it is. This is for work that goes on while the user does something
//! else: what is checked at startup, looking for Git repositories, and the analysis of the code.
//!
//! # State it owns
//! A line for each process that was started, also after it ended.
//!
//! # Why it is built this way
//! - Nobody starts work of their own in the background. So the user sees all of it in one place, and can stop it.
//! - No process can hold up the app. One that gives no sign of life for too long is ended, and one that breaks only shows why.
//! - A process is known by its name. Starting it again ends the one before, so the repositories of an old project are never
//!   looked for beside those of the new one.
//!
//! # Known weaknesses
//! Work that blocks a thread, such as a question of the Keychain, cannot be ended. It is only no longer waited for.

#[cfg(test)]
mod tests;

use std::{
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::Duration,
};

use async_trait::async_trait;
use tokio::{
    sync::watch,
    task::{AbortHandle, JoinError, JoinHandle},
    time::timeout,
};
use tokio_util::task::TaskTracker;
use uuid::Uuid;

use crate::Threads;

/// Work in the background.
#[async_trait]
pub trait Process: Send + Sync {
    /// What it is about, in a word or two for the user, such as "Key store". There is one process of each name.
    fn name(&self) -> &str;

    /// How long it may give no sign of life. `None` when it only waits for something to happen, as long as the app runs.
    fn patience(&self) -> Option<Duration>;

    /// Does it. The error is for the user. It can run again, after it ended or was stopped.
    async fn run(&self, signs: SignsOfLife) -> Result<(), String>;
}

/// With this a process shows that it still works.
#[derive(Clone, Default)]
pub struct SignsOfLife(watch::Sender<String>);

impl SignsOfLife {
    /// Tells the user how far it is, in a few words.
    pub fn tell(&self, how_far: impl Into<String>) {
        self.0.send_replace(how_far.into());
    }

    /// Shows that it still works, with nothing new for the user.
    pub fn alive(&self) {
        self.0.send_modify(|_| {});
    }
}

/// How a process is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown {
    pub name: String,
    pub state: State,
    /// How far it is or was, in its own words. Often empty.
    pub how_far: String,
}

/// See [`Shown`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    Working,
    /// It waits for something to happen.
    Waiting,
    Done,
    /// The user stopped it.
    Stopped,
    /// It did not work, for this reason.
    Failed(String),
}

impl State {
    /// Whether it has not ended.
    pub fn goes_on(&self) -> bool {
        matches!(self, Self::Working | Self::Waiting)
    }
}

/// See the module. Cheap to share.
#[derive(Clone)]
pub struct Processes {
    started: Arc<Mutex<Vec<Started>>>,
    shown: Arc<watch::Sender<Vec<Shown>>>,
    threads: Threads,
    /// Knows when all work has really ended.
    works: TaskTracker,
}

struct Started {
    process: Arc<dyn Process>,
    /// Only this run may say how the process is. One that was stopped or replaced may not know it yet.
    run: Uuid,
    /// Ends the one that looks after it, and the work with it.
    end: AbortHandle,
}

impl Processes {
    /// Nothing works yet.
    pub fn new(threads: Threads) -> Self {
        Self {
            started: Arc::default(),
            shown: Arc::default(),
            threads,
            works: TaskTracker::new(),
        }
    }

    /// Tells how each process is, in the order they were first started.
    pub fn shown(&self) -> watch::Receiver<Vec<Shown>> {
        self.shown.subscribe()
    }

    /// Starts a process, in place of the one with the same name.
    pub fn start(&self, process: Arc<dyn Process>) {
        let (name, run) = (process.name().to_owned(), Uuid::new_v4());
        let mut started = self.started();
        if let Some(before) = started.iter().position(|one| one.process.name() == name) {
            started.remove(before).end.abort();
        }
        self.show(Shown {
            name,
            state: State::Working,
            how_far: String::new(),
        });
        let looks_after = look_after(self.clone(), process.clone(), run);
        let end = self.threads.start(looks_after).abort_handle();
        started.push(Started { process, run, end });
    }

    /// Runs a process once more, for example after it failed.
    pub fn again(&self, name: &str) {
        let started = self.started();
        let process = started.iter().find(|one| one.process.name() == name);
        let process = process.map(|one| one.process.clone());
        drop(started);
        if let Some(process) = process {
            self.start(process);
        }
    }

    /// Ends a process that works.
    pub fn stop(&self, name: &str) {
        let mut started = self.started();
        let Some(one) = started.iter_mut().find(|one| one.process.name() == name) else {
            return;
        };
        one.end.abort();
        one.run = Uuid::nil();
        self.shown.send_if_modified(|all| {
            let works = |one: &&mut Shown| one.name == name && one.state.goes_on();
            let line = all.iter_mut().find(works);
            line.map(|line| line.state = State::Stopped).is_some()
        });
    }

    /// Ends all work, because the app quits, and waits until it has ended. Programs that a process started end with it.
    pub async fn end(&self) {
        for one in self.started().iter() {
            one.end.abort();
        }
        self.works.close();
        self.works.wait().await;
    }

    fn started(&self) -> MutexGuard<'_, Vec<Started>> {
        self.started.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn show(&self, line: Shown) {
        self.shown.send_modify(
            |all| match all.iter_mut().find(|one| one.name == line.name) {
                Some(before) => *before = line,
                None => all.push(line),
            },
        );
    }

    fn show_from(&self, run: Uuid, line: Shown) {
        let started = self.started();
        if started.iter().any(|one| one.run == run) {
            self.show(line);
        }
    }
}

/// Ends the work when nobody looks after it any more.
struct Work(JoinHandle<Result<(), String>>);

impl Drop for Work {
    fn drop(&mut self) {
        self.0.abort();
    }
}

async fn look_after(processes: Processes, process: Arc<dyn Process>, run: Uuid) {
    let (name, patience) = (process.name().to_owned(), process.patience());
    let while_it_works = patience.map_or(State::Waiting, |_| State::Working);
    let show = |state, how_far| {
        let line = Shown {
            name: name.clone(),
            state,
            how_far,
        };
        processes.show_from(run, line);
    };
    show(while_it_works.clone(), String::new());
    let (signs, mut heard) = watch::channel(String::new());
    // On its own, so that a bug in a process shows as its failure.
    let work = async move { process.run(SignsOfLife(signs)).await };
    let work = processes.works.track_future(work);
    let mut work = Work(processes.threads.start(work));
    loop {
        let sign = async {
            tokio::select! {
                biased;
                ended = &mut work.0 => Some(ended),
                // Without a sender it is about to end.
                Ok(()) = heard.changed() => None,
            }
        };
        let ended = match timeout(patience.unwrap_or(Duration::MAX), sign).await {
            Ok(ended) => ended.map(how_it_ended),
            Err(_) => Some(no_answer(patience)),
        };
        let how_far = heard.borrow_and_update().clone();
        match ended {
            Some(state) => return show(state, how_far),
            None => show(while_it_works.clone(), how_far),
        }
    }
}

fn no_answer(patience: Option<Duration>) -> State {
    let seconds = patience.unwrap_or_default().as_secs();
    State::Failed(format!("There was no answer for {seconds} seconds."))
}

fn how_it_ended(ended: Result<Result<(), String>, JoinError>) -> State {
    match ended {
        Ok(Ok(())) => State::Done,
        Ok(Err(why)) => State::Failed(why),
        Err(broke) => State::Failed(format!("This is a mistake in Rusty: {broke}")),
    }
}
