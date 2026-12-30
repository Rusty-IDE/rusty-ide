//! The parts of a project that need the core.

use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{Duration, SystemTime},
};

use async_trait::async_trait;
use rusty_app::{
    changes::Changes,
    chats::{ChatId, Chats, Fill, Heard, Loaded, Message, SavedChat, Spot, Steer, Wish},
    library::{Item, Listed, Origin, Shelf},
    models::PickedModel,
    runs::{self, Ending, How, Kind, Run, RunId, Runs, Step, Timeline, Used},
    state::SharedState,
};
use tokio::sync::mpsc::Sender;

/// Remembers what was said, in which chat, what the user wished for, and who should answer. It never does. The runs are made by the tests.
#[derive(Default)]
pub struct Notebook(
    pub Mutex<Vec<String>>,
    pub Mutex<Option<ChatId>>,
    pub Mutex<Vec<Wish>>,
    pub Arc<MadeUpRuns>,
    pub Mutex<Vec<PickedModel>>,
    pub Mutex<Vec<Option<Spot>>>,
    pub Before,
);

/// The chat that was saved before the app started.
#[derive(Default)]
pub struct Before {
    pub chat: Mutex<Option<SavedChat>>,
    pub fill: Mutex<Option<Fill>>,
}

#[async_trait]
impl Chats for Notebook {
    async fn list(&self) -> Result<Vec<SavedChat>, String> {
        Ok(self.6.chat.lock().unwrap().iter().cloned().collect())
    }

    async fn load(&self, _: ChatId) -> Result<Loaded, String> {
        Ok(Loaded {
            fill: *self.6.fill.lock().unwrap(),
            ..Loaded::default()
        })
    }

    fn say(&self, message: Message, _: Sender<Heard>) {
        let said = format!("{} to {}", message.text, message.crew.picked.label());
        self.0.lock().unwrap().push(said);
        *self.1.lock().unwrap() = Some(message.chat);
        self.2.lock().unwrap().push(message.wish);
        self.4.lock().unwrap().push(message.crew.picked);
        self.5.lock().unwrap().push(message.spot);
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

/// The runs that a test puts here. Each has a reply and a tool, which still works when the run does.
#[derive(Default)]
pub struct MadeUpRuns(pub Mutex<Vec<Run>>);

pub fn run(chat: ChatId, title: &str, ending: Ending) -> Run {
    let is_over = ending != Ending::Working;
    Run {
        // The tests need no other number for it.
        id: RunId(ChatId::new().0),
        chat,
        title: title.into(),
        model: "made-up/large".into(),
        ending,
        how: "As it is",
        began: SystemTime::now(),
        when: "12:00".into(),
        took: is_over.then_some(Duration::from_secs(3)),
        tool_calls: 1,
        helpers: 0,
        used: Used::default(),
    }
}

#[async_trait]
impl Runs for MadeUpRuns {
    async fn list(&self) -> Result<runs::Listed, String> {
        Ok(runs::Listed {
            runs: self.0.lock().unwrap().clone(),
            uses: vec![],
        })
    }

    async fn look(&self, run: &Run) -> Result<Timeline, String> {
        let mut reply = Step::new((run.id, 1), Kind::Model, "Model", Duration::ZERO);
        reply.about = run.title.clone();
        reply.took = Some(Duration::from_secs(1));
        reply.how = How::Done;
        let mut tool = Step::new((run.id, 2), Kind::Tool, "read_file", Duration::from_secs(1));
        if run.took.is_some() {
            tool.took = Some(Duration::from_secs(2));
            tool.how = How::Done;
        }
        Ok(Timeline {
            steps: vec![reply, tool],
            length: Duration::from_secs(3),
        })
    }
}
