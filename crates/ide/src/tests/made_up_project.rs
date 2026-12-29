//! The parts of a project that need the core.

use std::{path::PathBuf, sync::Mutex};

use async_trait::async_trait;
use rusty_app::{
    changes::Changes,
    chats::{ChatId, Chats, Heard, Loaded, Message, SavedChat, Steer, Wish},
    library::{Item, Listed, Origin, Shelf},
    state::SharedState,
};
use tokio::sync::mpsc::Sender;

/// Remembers what was said, in which chat, and what the user wished for. It never answers.
#[derive(Default)]
pub struct Notebook(
    pub Mutex<Vec<String>>,
    pub Mutex<Option<ChatId>>,
    pub Mutex<Vec<Wish>>,
);

#[async_trait]
impl Chats for Notebook {
    async fn list(&self) -> Result<Vec<SavedChat>, String> {
        Ok(vec![])
    }

    async fn load(&self, _: ChatId) -> Result<Loaded, String> {
        Ok(Loaded::default())
    }

    fn say(&self, message: Message, _: Sender<Heard>) {
        let said = format!("{} to {}", message.text, message.model);
        self.0.lock().unwrap().push(said);
        *self.1.lock().unwrap() = Some(message.chat);
        self.2.lock().unwrap().push(message.wish);
    }

    fn steer(&self, _: ChatId, _: Steer) {}
}

/// Takes away what is kept or undone, and remembers it.
pub struct Decisions(pub Mutex<Vec<String>>, pub SharedState);

impl Decisions {
    fn settle(&self, chat: ChatId, what: String) {
        self.0.lock().unwrap().push(what);
        self.1.change(|state| {
            state.changes.remove(&chat);
        });
    }
}

#[async_trait]
impl Changes for Decisions {
    async fn look(&self, _: ChatId) {}

    async fn keep(&self, chat: ChatId, except: Vec<String>) -> Result<(), String> {
        self.settle(chat, format!("kept except {except:?}"));
        Ok(())
    }

    async fn undo(&self, chat: ChatId, except: Vec<String>) -> Result<(), String> {
        self.settle(chat, format!("undone except {except:?}"));
        self.1.change(|state| {
            state.undone.insert(chat);
        });
        Ok(())
    }
}

/// Has one thing on it, and makes files that nobody can use.
pub struct MadeUpShelf;

#[async_trait]
impl Shelf for MadeUpShelf {
    async fn list(&self) -> Listed {
        Listed {
            items: vec![Item {
                name: "release".into(),
                title: "Release".into(),
                about: "Test → Publish".into(),
                origin: Origin::Rusty,
                can_pick: true,
            }],
            problems: vec!["broken.md: it has no title".into()],
        }
    }

    async fn create(&self, title: String) -> Result<PathBuf, String> {
        Err(format!("{title} cannot be made."))
    }

    async fn customize(&self, name: String) -> Result<PathBuf, String> {
        Err(format!("{name} cannot be changed."))
    }
}
