//! Keeps and undoes changes with the core.

use std::sync::Arc;

use async_trait::async_trait;
use rusty_core::{
    front_door::{Core, SettleError},
    protocol::WorkspacePath,
    tools::{self, Decision, Decisions, Place, Since},
};
use tokio::sync::{Mutex, MutexGuard};

use crate::{chats::ChatId, state::SharedState, threads::blocking, Threads};

use super::{patch::patch, ChangedFile, Changes, OpenChanges, Stage};

/// The changes in the chats of one core. Cheap to share.
#[derive(Clone)]
pub struct CoreChanges {
    core: Core,
    state: SharedState,
    threads: Threads,
    /// The core refuses a chat that is in use, also when this only looks at it.
    in_use: Arc<Mutex<()>>,
}

impl CoreChanges {
    pub fn new(core: Core, state: SharedState, threads: Threads) -> Self {
        Self {
            core,
            state,
            threads,
            in_use: Arc::default(),
        }
    }

    /// While this is held, no chat is looked at here. A run has to start then, because the core would refuse it otherwise.
    pub async fn nobody_looks(&self) -> MutexGuard<'_, ()> {
        self.in_use.lock().await
    }

    /// Nothing is shown while the agent works, because it goes on with these changes or keeps them.
    pub fn hide(&self, chat: ChatId) {
        self.state.change(|state| drop(state.changes.remove(&chat)));
    }

    /// See [`Changes::look`]. Only on [`Threads`].
    pub async fn find(&self, chat: ChatId) {
        let _in_use = self.in_use.lock().await;
        self.show(chat).await;
    }

    async fn show(&self, chat: ChatId) {
        let found = self.core.open_changes(chat.into()).await;
        // A chat that is in use shows them when its run is over.
        let open = found.ok().flatten().filter(|open| !open.files.is_empty());
        let open = match open {
            Some(open) => blocking(move || Ok(shown(open))).await.ok(),
            None => None,
        };
        self.state.change(|state| match open {
            Some(open) => drop(state.changes.insert(chat, Arc::new(open))),
            None => drop(state.changes.remove(&chat)),
        });
    }

    /// What the user decided about single files. Whoever loses what someone else changed was warned before.
    fn decisions(&self, chat: ChatId, except: &[String]) -> Result<Decisions, String> {
        let state = self.state.now();
        let open = state
            .changes
            .get(&chat)
            .ok_or("There is nothing to keep or undo any more.")?;
        let decided = open.files.iter().filter_map(|file| {
            let decision = if except.contains(&file.path) {
                Decision::Leave
            } else if file.changed_by_others {
                Decision::Overwrite
            } else {
                return None;
            };
            let path = WorkspacePath::new(&file.path).map_err(|why| why.to_string());
            Some(path.map(|path| (path, decision)))
        });
        decided.collect()
    }
}

#[async_trait]
impl Changes for CoreChanges {
    async fn look(&self, chat: ChatId) {
        let changes = self.clone();
        let looked = async move {
            changes.find(chat).await;
            Ok(())
        };
        // Without an answer nothing is shown, and the files are safe.
        drop(self.threads.run(looked).await);
    }

    async fn keep(&self, chat: ChatId, except: Vec<String>) -> Result<(), String> {
        let changes = self.clone();
        let kept = async move {
            let _in_use = changes.in_use.lock().await;
            let decisions = changes.decisions(chat, &except)?;
            let kept = changes.core.keep_changes(chat.into(), &decisions).await;
            changes.show(chat).await;
            kept.map_err(explained)
        };
        self.threads.run(kept).await
    }

    async fn undo(&self, chat: ChatId, except: Vec<String>) -> Result<(), String> {
        let changes = self.clone();
        let undone = async move {
            let _in_use = changes.in_use.lock().await;
            let decisions = changes.decisions(chat, &except)?;
            let undone = changes.core.undo_changes(chat.into(), &decisions).await;
            changes.show(chat).await;
            undone.map_err(explained)?;
            changes.state.change(|state| {
                state.undone.insert(chat);
            });
            Ok(())
        };
        self.threads.run(undone).await
    }
}

fn shown(open: tools::Changes) -> OpenChanges {
    let files = open.files.into_iter().map(|file| ChangedFile {
        path: file.path.as_str().into(),
        patch: patch(
            file.path.as_str(),
            file.before.as_deref(),
            file.after.as_deref(),
        ),
        changed_by_others: file.since == Since::ChangedByOthers,
    });
    let stage = match open.place {
        Place::OnlyInTheChat => Stage::Drafts,
        Place::InTheProject if open.run_finished => Stage::Finished,
        Place::InTheProject => Stage::Unfinished,
    };
    OpenChanges {
        stage,
        files: files.collect(),
        may_be_more: open.may_be_more,
    }
}

/// Why nothing was changed, for the user.
fn explained(problem: SettleError) -> String {
    match problem {
        SettleError::InUse { .. } => {
            "An agent works in this project. Wait until it is done, or stop it.".into()
        }
        SettleError::NothingOpen => "There is nothing to keep or undo any more.".into(),
        SettleError::NotDecided(files) => {
            let files: Vec<_> = files.iter().map(WorkspacePath::as_str).collect();
            let files = files.join(", ");
            format!(
                "Someone else changed a file in this moment: {files}. Look at it, and try again."
            )
        }
        SettleError::Unavailable(why) => why.0,
    }
}
