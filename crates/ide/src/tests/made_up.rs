//! A made-up app behind the interfaces: no core, no network, and no keys.

use std::{
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::Duration,
};

use async_trait::async_trait;
use gpui_kit::{AnyWindowHandle, AppContext as _, TestAppContext};
use rusty_app::{
    changes::Changes,
    chats::{ChatId, Chats, Heard, Message, SavedChat, Transcript},
    files::{Documents, Files},
    memory::Memory,
    models::{
        Account, Accounts, InBrowser, Models, OfferedModel, OfferedModels, Provider, Step, Way, Who,
    },
    processes::{Process, Processes, SignsOfLife},
    programs::Program,
    projects::{repositories::FindRepositories, Place, Project, Projects},
    saved::JsonFile,
    settings::Settings,
    state::SharedState,
    RustyApp, Threads,
};
use tokio::sync::{mpsc::Sender, watch, Notify};

use crate::{theme, window::MainWindow};

use super::computer::{files, folder, terminals};

/// Remembers what was said and in which chat, and never answers.
#[derive(Default)]
pub struct Notebook(pub Mutex<Vec<String>>, pub Mutex<Option<ChatId>>);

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
        *self.1.lock().unwrap() = Some(message.chat);
    }

    fn stop(&self, _: ChatId) {}
}

pub static PROGRAM: Program = Program {
    name: "tool",
    maker: "Somebody",
    version: "1",
    address: "",
    checksum: "",
    download_size: 2_000_000,
    size: 3_000_000,
    file: "",
};

/// One provider, where the user signs in with a code and needs a program for it.
#[derive(Clone, Default)]
pub struct OneProvider {
    is_signed_in: Arc<AtomicBool>,
    is_downloaded: Arc<AtomicBool>,
    /// The user entered the code.
    pub entered: Arc<Notify>,
}

#[async_trait]
impl Account for OneProvider {
    fn way(&self) -> Way<'_> {
        Way::Browser(self)
    }

    async fn who(&self) -> Result<Who, String> {
        let is_signed_in = self.is_signed_in.load(Ordering::SeqCst);
        Ok(if is_signed_in {
            Who::Named("octocat".into())
        } else {
            Who::Nobody
        })
    }

    async fn sign_out(&self) -> Result<(), String> {
        self.is_signed_in.store(false, Ordering::SeqCst);
        Ok(())
    }
}

#[async_trait]
impl InBrowser for OneProvider {
    fn needs(&self) -> Option<&'static Program> {
        let is_there = self.is_downloaded.load(Ordering::SeqCst);
        (!is_there).then_some(&PROGRAM)
    }

    async fn download(&self, _: &SignsOfLife) -> Result<(), String> {
        self.is_downloaded.store(true, Ordering::SeqCst);
        Ok(())
    }

    async fn sign_in(&self, show: &(dyn Fn(Step) + Send + Sync)) -> Result<Who, String> {
        show(Step {
            page: "https://made.up/device".into(),
            code: Some("AB-12".into()),
        });
        self.entered.notified().await;
        self.is_signed_in.store(true, Ordering::SeqCst);
        Ok(Who::Named("octocat".into()))
    }
}

static PROVIDER: [Provider; 1] = [Provider {
    label: "Made up",
    name: "made-up",
}];

#[async_trait]
impl Models for OneProvider {
    fn providers(&self) -> &'static [Provider] {
        &PROVIDER
    }

    fn account(&self, _: &Provider) -> Arc<dyn Account> {
        Arc::new(self.clone())
    }

    async fn list(&self, _: &'static Provider) -> Result<OfferedModels, String> {
        Ok(OfferedModels {
            models: vec![OfferedModel {
                name: "small".into(),
                label: "Small".into(),
            }],
            suggested: Some("small".into()),
        })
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

    fn patience(&self) -> Option<Duration> {
        Some(Duration::from_secs(5))
    }

    async fn run(&self, _: SignsOfLife) -> Result<(), String> {
        Err("it is broken".into())
    }
}

/// Takes away what is kept or undone, and remembers it.
pub struct Decisions(pub Mutex<Vec<String>>, SharedState);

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

    async fn keep(&self, chat: ChatId) -> Result<(), String> {
        self.settle(chat, "kept".into());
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

pub struct Bench {
    pub said: Arc<Notebook>,
    pub decisions: Arc<Decisions>,
    pub memory: Arc<JsonFile<Memory>>,
    pub settings: Arc<JsonFile<Settings>>,
    pub provider: OneProvider,
    pub app: RustyApp,
    pub folder: tempfile::TempDir,
}

fn project(
    folder: &Path,
    files: Arc<dyn Files>,
    said: &Arc<Notebook>,
    decisions: &Arc<Decisions>,
) -> Arc<Project> {
    Arc::new(Project::new(
        folder.into(),
        said.clone(),
        files,
        decisions.clone(),
    ))
}

pub fn bench() -> Bench {
    let folder = folder();
    let said = Arc::new(Notebook::default());
    let state = SharedState::default();
    let decisions = Arc::new(Decisions(Mutex::default(), state.clone()));
    let threads = Threads::new().unwrap();
    let files = files(&threads);
    let project = project(folder.path(), files.clone(), &said, &decisions);
    let find_repositories = FindRepositories {
        project: project.clone(),
        state: state.clone(),
    };
    let memory = Arc::new(JsonFile::open(folder.path().join("memory.json")).0);
    let settings = Arc::new(JsonFile::<Settings>::open(folder.path().join("settings.json")).0);
    let provider = OneProvider::default();
    let models = Arc::new(provider.clone());
    let processes = Processes::new(threads.clone());
    let app = RustyApp {
        terminals: terminals(),
        documents: Documents::new(files, threads.clone()),
        accounts: Accounts::new(models.clone(), processes.clone(), state.clone(), threads),
        settings: settings.clone(),
        memory: memory.clone(),
        state,
        models,
        projects: Arc::new(AlwaysOpen(watch::Sender::new(Place::Project(project)))),
        processes,
        startup: vec![Arc::new(Broken), Arc::new(find_repositories)],
        problems: vec!["a problem".into()],
    };
    Bench {
        said,
        decisions,
        memory,
        settings,
        provider,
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
        crate::bind_keys(cx);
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
