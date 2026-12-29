//! A made-up app behind the interfaces: no core, no network, and no keys.

use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
    time::Duration,
};

use async_trait::async_trait;
use gpui_kit::{AnyWindowHandle, AppContext as _, TestAppContext};
use rusty_app::{
    chats::{ChatId, Chats, Heard, Message, SavedChat, Transcript},
    files::{Entry, Files},
    memory::Memory,
    models::{Models, OfferedModels, Provider, SignIn},
    processes::{Process, Processes, SignsOfLife},
    projects::{repositories::FindRepositories, Place, Project, Projects},
    saved::JsonFile,
    settings::Settings,
    state::SharedState,
    RustyApp, Threads,
};
use tokio::sync::{mpsc::Sender, watch};

use crate::{theme, window::MainWindow};

/// Remembers what was said, and never answers.
#[derive(Default)]
pub struct Notebook(pub Mutex<Vec<String>>);

#[async_trait]
impl Chats for Notebook {
    async fn list(&self) -> Result<Vec<SavedChat>, String> {
        Ok(vec![])
    }

    async fn load(&self, _: ChatId) -> Result<Transcript, String> {
        Ok(Transcript::default())
    }

    fn say(&self, message: Message, _: Sender<Heard>) {
        let said = format!("{} to {}", message.text, message.model);
        self.0.lock().unwrap().push(said);
    }

    fn stop(&self, _: ChatId) {}
}

struct OneProvider;

static PROVIDER: [Provider; 1] = [Provider {
    label: "Made up",
    name: "made-up",
    sign_in: SignIn::Key,
}];

#[async_trait]
impl Models for OneProvider {
    fn providers(&self) -> &'static [Provider] {
        &PROVIDER
    }

    fn key_place(&self) -> &'static str {
        "a drawer"
    }

    async fn list(&self, _: &'static Provider) -> Result<OfferedModels, String> {
        Ok(OfferedModels::default())
    }

    async fn save_key(&self, _: &'static Provider, _: String) -> Result<(), String> {
        Ok(())
    }
}

/// One project that is always open.
struct AlwaysOpen(watch::Sender<Place>);

#[async_trait]
impl Projects for AlwaysOpen {
    fn place(&self) -> watch::Receiver<Place> {
        self.0.subscribe()
    }

    async fn open(&self, _: PathBuf) -> Result<(), String> {
        Ok(())
    }
}

/// A process that never works.
struct Broken;

#[async_trait]
impl Process for Broken {
    fn name(&self) -> &'static str {
        "Broken"
    }

    fn patience(&self) -> Duration {
        Duration::from_secs(5)
    }

    async fn run(&self, _: SignsOfLife) -> Result<(), String> {
        Err("it is broken".into())
    }
}

/// One file in every folder.
struct OneFile;

#[async_trait]
impl Files for OneFile {
    async fn list(&self, folder: PathBuf) -> Result<Vec<Entry>, String> {
        Ok(vec![Entry {
            path: folder.join("a.rs"),
            name: "a.rs".into(),
            is_folder: false,
        }])
    }

    async fn read(&self, _: PathBuf) -> Result<String, String> {
        Ok("fn main() {}".into())
    }
}

pub struct Bench {
    pub said: Arc<Notebook>,
    pub memory: Arc<JsonFile<Memory>>,
    pub settings: Arc<JsonFile<Settings>>,
    pub app: RustyApp,
    pub folder: tempfile::TempDir,
}

pub fn bench() -> Bench {
    let folder = tempfile::tempdir().unwrap();
    let said = Arc::new(Notebook::default());
    for repository in ["one", "two"] {
        std::fs::create_dir_all(folder.path().join(repository).join(".git")).unwrap();
    }
    let project = Project::new(folder.path().into(), said.clone(), Arc::new(OneFile));
    let project = Arc::new(project);
    let state = SharedState::default();
    let find_repositories = FindRepositories {
        project: project.clone(),
        state: state.clone(),
    };
    let memory = Arc::new(JsonFile::open(folder.path().join("memory.json")).0);
    let settings = Arc::new(JsonFile::<Settings>::open(folder.path().join("settings.json")).0);
    let app = RustyApp {
        settings: settings.clone(),
        memory: memory.clone(),
        state,
        models: Arc::new(OneProvider),
        projects: Arc::new(AlwaysOpen(watch::Sender::new(Place::Project(project)))),
        processes: Processes::new(Threads::new().unwrap()),
        startup: vec![Arc::new(Broken), Arc::new(find_repositories)],
        problems: vec!["a problem".into()],
    };
    Bench {
        said,
        memory,
        settings,
        app,
        folder,
    }
}

pub fn open(app: RustyApp, cx: &mut TestAppContext) -> AnyWindowHandle {
    // The startup runs on real threads, which the test clock knows nothing about.
    cx.executor().allow_parking();
    cx.update(|cx| {
        gpui_kit::init(cx);
        theme::load(cx).unwrap();
    });
    let window = cx.add_window(|window, cx| {
        let main = cx.new(|cx| MainWindow::new(app, window, cx));
        gpui_kit::component::Root::new(main, window, cx)
    });
    settle(cx);
    window.into()
}

/// Lets the real threads work, and shows what came of it.
pub fn settle(cx: &TestAppContext) {
    for _ in 0..10 {
        std::thread::sleep(Duration::from_millis(10));
        cx.run_until_parked();
    }
}
