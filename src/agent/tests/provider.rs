//! A provider that only exists here, and a project for it.

use std::{
    collections::{HashMap, VecDeque},
    mem::ManuallyDrop,
    sync::{Arc, Mutex},
    time::Duration,
};

use async_trait::async_trait;
use rusty_core::{
    models::{AuthHeaders, Transport, WireFailure, WireFrame, WireFrames, WireRequest},
    protocol::{ConversationId, RunOutcome, RunScope, SavedEntry, Secret},
};
use serde_json::{json, Value};
use tempfile::TempDir;
use tokio::sync::{
    mpsc::{channel, Receiver, Sender},
    Notify,
};
use uuid::Uuid;

use super::super::{
    codex_sign_in::CodexSignIn,
    keys::{KeyStore, Keys},
    Agents, Asked, Heard, Project, Provider, Request, Work,
};

/// What the model does when it is asked.
pub enum Turn {
    Say(&'static str),
    Call(&'static str, Value),
    /// Answers when the test goes on.
    WaitFor(Arc<Notify>, &'static str),
}

/// Answers like OpenRouter.
pub struct MadeUp {
    turns: Mutex<VecDeque<Turn>>,
    pub bodies: Mutex<Vec<Value>>,
    pub signed: Mutex<Vec<String>>,
}

fn frame(delta: Value, end: &str) -> String {
    let choice = json!({ "index": 0, "delta": delta, "finish_reason": end });
    json!({ "choices": [choice] }).to_string()
}

fn says(text: &str) -> String {
    frame(json!({ "content": text }), "stop")
}

fn calls(tool: &str, arguments: &Value) -> String {
    let function = json!({ "name": tool, "arguments": arguments.to_string() });
    let call = json!({ "index": 0, "id": "call-1", "type": "function", "function": function });
    frame(json!({ "tool_calls": [call] }), "tool_calls")
}

#[async_trait]
impl Transport for MadeUp {
    async fn send(
        &self,
        request: WireRequest,
        auth: &AuthHeaders,
        scope: &RunScope,
    ) -> Result<Box<dyn WireFrames>, WireFailure> {
        let signed = auth.headers.iter().map(|(_, key)| key.reveal().to_owned());
        self.signed.lock().unwrap().extend(signed);
        self.bodies.lock().unwrap().extend(request.body);
        let turn = self.turns.lock().unwrap().pop_front();
        let answer = match turn.expect("the run asks no more than expected") {
            Turn::Say(text) => says(text),
            Turn::Call(tool, arguments) => calls(tool, &arguments),
            Turn::WaitFor(go_on, text) => tokio::select! {
                () = go_on.notified() => says(text),
                () = scope.cancel.cancelled() => return Err(WireFailure::Cancelled),
            },
        };
        Ok(Box::new(Frames(vec![answer].into())))
    }

    async fn fetch(&self, _: WireRequest, _: &AuthHeaders) -> Result<Value, WireFailure> {
        let model = |id: &str| json!({ "id": id, "name": id, "context_length": 100_000, "supported_parameters": ["tools"] });
        Ok(json!({ "data": [model("large"), model("small")] }))
    }

    async fn exchange(&self, _: &str, _: Vec<(String, Secret)>) -> Result<Secret, WireFailure> {
        Err(WireFailure::TimedOut)
    }
}

struct Frames(VecDeque<String>);

#[async_trait]
impl WireFrames for Frames {
    async fn next(&mut self) -> Option<Result<WireFrame, WireFailure>> {
        let data = self.0.pop_front()?;
        Some(Ok(WireFrame { event: None, data }))
    }
}

/// Keeps keys only in memory, so that no test touches the real ones.
#[derive(Clone, Default)]
pub struct Drawer(pub Arc<Mutex<HashMap<String, String>>>);

impl KeyStore for Drawer {
    fn read(&self, name: &str) -> Result<Option<String>, String> {
        Ok(self.0.lock().unwrap().get(name).cloned())
    }

    fn write(&self, name: &str, key: &str) -> Result<(), String> {
        self.0.lock().unwrap().insert(name.into(), key.into());
        Ok(())
    }
}

/// An open project in an empty folder, with one chat.
pub struct Bench {
    pub provider: Arc<MadeUp>,
    pub drawer: Drawer,
    pub project: Project,
    pub chat: ConversationId,
    pub heard: Receiver<Heard>,
    tell: Sender<Heard>,
    pub folder: TempDir,
    /// Its threads end with the tests. They cannot be ended here, because a test is itself work on such threads.
    _agents: ManuallyDrop<Agents>,
}

pub fn openrouter() -> &'static Provider {
    Provider::named("openrouter").unwrap()
}

/// With a saved key, and a model that does this.
pub async fn bench(turns: Vec<Turn>) -> Bench {
    let provider = Arc::new(MadeUp {
        turns: Mutex::new(turns.into()),
        bodies: Mutex::default(),
        signed: Mutex::default(),
    });
    let folder = tempfile::tempdir().unwrap();
    let drawer = Drawer::default();
    let codex = CodexSignIn::at(&folder.path().join("codex"));
    let keys = Keys::new(Box::new(drawer.clone()), codex);
    let agents = Agents::with(provider.clone(), keys).unwrap();
    let project = agents.open(folder.path().into()).await.unwrap();
    let saved = project.save_key(openrouter(), Secret::new("a-key".into()));
    saved.await.unwrap();
    let (tell, heard) = channel(8);
    Bench {
        provider,
        drawer,
        project,
        chat: ConversationId(Uuid::from_u128(7)),
        heard,
        tell,
        folder,
        _agents: ManuallyDrop::new(agents),
    }
}

impl Bench {
    pub fn say(&self, text: &str) {
        let work = Work {
            chat: self.chat,
            text: text.into(),
            provider: openrouter(),
            model: "large".into(),
        };
        self.project.say(work, self.tell.clone());
    }

    async fn hears(&mut self) -> Heard {
        let heard = tokio::time::timeout(Duration::from_secs(20), self.heard.recv());
        heard.await.expect("it comes soon").expect("it goes on")
    }

    /// Waits until the agent asks something.
    pub async fn asks(&mut self) -> Request {
        loop {
            match self.hears().await {
                Heard::Asked(request) => return request,
                Heard::Update(_) => {}
                Heard::NotStarted(why) => panic!("{why}"),
                Heard::Over(outcome, _) => panic!("{outcome:?}"),
            }
        }
    }

    /// Waits for the end of the run.
    pub async fn ends(&mut self) -> (RunOutcome, Vec<SavedEntry>) {
        loop {
            match self.hears().await {
                Heard::Over(outcome, entries) => return (outcome, entries),
                Heard::Update(_) => {}
                Heard::NotStarted(why) => panic!("{why}"),
                Heard::Asked(Request { asked, .. }) => match asked {
                    Asked::Approval(asked) => panic!("{asked:?}"),
                    Asked::Question(asked) => panic!("{asked:?}"),
                },
            }
        }
    }
}
