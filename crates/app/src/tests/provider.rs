//! A provider that only exists here, and a project for it.

use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
    time::Duration,
};

use async_trait::async_trait;
use rusty_core::{
    models::{AuthHeaders, Transport, WireFailure, WireFrame, WireFrames, WireRequest},
    protocol::{RunOutcome, RunScope, SavedEntry, Secret},
};
use serde_json::{json, Value};
use tempfile::TempDir;
use tokio::sync::{
    mpsc::{channel, Receiver, Sender},
    Notify,
};
use uuid::Uuid;

use crate::{
    chats::{ChatId, Heard, Message, News, Request, Wish},
    files::{Documents, FilesOnDisk},
    memory::Memory,
    models::{Accounts, CodexProgram, CodexSignIn, ConnectedModels, Keys, Models, Provider},
    platform::Platform,
    processes::Processes,
    projects::{Needs, OpenedProjects, Place, Project, Projects},
    saved::{JsonFile, Saved},
    settings::Settings,
    state::SharedState,
    Threads,
};

use super::{codex_program::MadeUpProgram, drawer::Drawer};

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
    /// The user entered the code of a sign-in.
    pub entered: Notify,
}

impl MadeUp {
    fn new(turns: Vec<Turn>) -> Self {
        Self {
            turns: Mutex::new(turns.into()),
            bodies: Mutex::default(),
            signed: Mutex::default(),
            entered: Notify::default(),
        }
    }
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
        let headers = auth.headers.iter();
        let signed = headers.map(|(name, key)| format!("{name}: {}", key.reveal()));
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

    async fn fetch(&self, request: WireRequest, _: &AuthHeaders) -> Result<Value, WireFailure> {
        if request.url.ends_with("/user") {
            return Ok(json!({ "login": "octocat" }));
        }
        let model = |id: &str| json!({ "id": id, "name": id, "context_length": 100_000, "supported_parameters": ["tools", "reasoning"] });
        Ok(json!({ "data": [model("large"), model("small")] }))
    }

    /// Signs in as soon as the test says that the user entered the code.
    async fn exchange(&self, url: &str, _: Vec<(String, Secret)>) -> Result<Secret, WireFailure> {
        let answer = if url.ends_with("/device/code") {
            let page = "https://github.com/login/device";
            json!({ "device_code": "d", "user_code": "AB-12", "verification_uri": page, "expires_in": 900 })
        } else {
            self.entered.notified().await;
            json!({ "access_token": "a-token" })
        };
        Ok(Secret::new(answer.to_string()))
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

/// An open project in an empty folder, with one chat.
pub struct Bench {
    pub provider: Arc<MadeUp>,
    pub drawer: Drawer,
    pub models: Arc<ConnectedModels>,
    pub settings: Arc<JsonFile<Settings>>,
    pub accounts: Accounts,
    pub projects: Arc<OpenedProjects>,
    pub memory: Arc<dyn Saved<Memory>>,
    pub project: Arc<Project>,
    pub documents: Documents,
    pub chat: ChatId,
    pub heard: Receiver<Heard>,
    tell: Sender<Heard>,
    pub folder: TempDir,
}

fn connected(
    provider: &Arc<MadeUp>,
    drawer: &Drawer,
    folder: &TempDir,
    settings: Arc<JsonFile<Settings>>,
) -> Arc<ConnectedModels> {
    let codex = CodexSignIn::new(folder.path().join("codex"));
    let keys = Arc::new(Keys::new(drawer.key_store(), codex));
    let codex = CodexProgram {
        programs: Arc::new(MadeUpProgram(folder.path().join("program"))),
        program: drawer.codex(),
    };
    let models = ConnectedModels::with(provider.clone(), keys, codex, Threads::current(), settings);
    Arc::new(models.unwrap().0)
}

fn accounts(models: &Arc<ConnectedModels>) -> Accounts {
    let threads = Threads::current();
    let processes = Processes::new(threads.clone());
    Accounts::new(models.clone(), processes, SharedState::default(), threads)
}

fn documents(platform: Arc<dyn Platform>) -> Documents {
    let threads = Threads::current();
    let files = FilesOnDisk {
        threads: threads.clone(),
        platform,
    };
    Documents::new(Arc::new(files), threads)
}

fn opened(projects: &OpenedProjects) -> Arc<Project> {
    match projects.place().borrow().clone() {
        Place::Project(project) => project,
        _ => panic!("it is open"),
    }
}

/// With a saved key, and a model that does this.
pub async fn bench(turns: Vec<Turn>) -> Bench {
    let provider = Arc::new(MadeUp::new(turns));
    let folder = tempfile::tempdir().unwrap();
    let drawer = Drawer::default();
    let file = |name| folder.path().join(name);
    let settings = Arc::new(JsonFile::open(file("settings.json")).0);
    let models = connected(&provider, &drawer, &folder, settings.clone());
    let accounts = accounts(&models);
    let memory: Arc<dyn Saved<Memory>> = Arc::new(JsonFile::open(file("memory.json")).0);
    let documents = documents(Arc::new(drawer.clone()));
    let projects = Arc::new(OpenedProjects::new(Needs {
        models: models.clone(),
        platform: Arc::new(drawer.clone()),
        memory: memory.clone(),
        settings: settings.clone(),
        processes: accounts.processes.clone(),
        state: accounts.state.clone(),
        documents: documents.clone(),
    }));
    projects.open(folder.path().into()).await.unwrap();
    let project = opened(&projects);
    let (tell, heard) = channel(8);
    let bench = Bench {
        provider,
        drawer,
        models,
        settings,
        accounts,
        projects,
        memory,
        project,
        documents,
        chat: ChatId(Uuid::from_u128(7)),
        heard,
        tell,
        folder,
    };
    bench.sign_in().await;
    bench
}

impl Bench {
    async fn sign_in(&self) {
        let openrouter = self.openrouter();
        let saved = self.accounts.save_key(&openrouter, "a-key".into());
        saved.await.unwrap();
    }

    pub fn openrouter(&self) -> Provider {
        self.models.provider("openrouter").unwrap()
    }

    pub fn say(&self, text: &str) {
        self.wish(text, Wish::default());
    }

    pub fn wish(&self, text: &str, wish: Wish) {
        self.send(text, self.openrouter(), wish);
    }

    pub fn say_to(&self, provider: Provider) {
        self.send("hi", provider, Wish::default());
    }

    fn send(&self, text: &str, provider: Provider, wish: Wish) {
        let message = Message {
            chat: self.chat,
            text: text.into(),
            provider,
            model: "large".into(),
            effort: None,
            wish,
        };
        self.project.chats().say(message, self.tell.clone());
    }

    async fn hears(&mut self) -> News {
        let heard = tokio::time::timeout(Duration::from_secs(20), self.heard.recv());
        heard.await.expect("it comes soon").expect("it goes on").0
    }

    /// Waits until the agent asks something.
    pub async fn asks(&mut self) -> Request {
        loop {
            match self.hears().await {
                News::Asked(request) => return request,
                News::Update(_) | News::Works(_) | News::AutoAnswered(_) => {}
                News::NotStarted(why) => panic!("{why}"),
                News::Over(outcome, _) => panic!("{outcome:?}"),
            }
        }
    }

    /// Waits for the end of the run.
    pub async fn ends(&mut self) -> (RunOutcome, Vec<SavedEntry>) {
        loop {
            match self.hears().await {
                News::Over(outcome, chat) => return (outcome, chat.unwrap().entries),
                News::Update(_) | News::Works(_) | News::AutoAnswered(_) => {}
                News::NotStarted(why) => panic!("{why}"),
                News::Asked(request) => panic!("{:?}", request.ask()),
            }
        }
    }
}
