//! A made-up app behind the interfaces: no core, no network, and no keys.

use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};

use async_trait::async_trait;
use gpui_kit::{AnyWindowHandle, AppContext as _, TestAppContext};
use rusty_app::{
    analysis::{AnalyseCode, CodeAnalysis, FollowCode},
    files::{Documents, Files, SystemWatcher},
    git::{FindRepositories, FollowRepositories},
    library::{Library, ReadLibrary},
    memory::Memory,
    models::Accounts,
    processes::{Process, Processes, SignsOfLife},
    projects::{Parts, Place, Project, Projects},
    saved::JsonFile,
    settings::Settings,
    state::SharedState,
    RustyApp, Threads,
};
use tokio::sync::watch;

use crate::{theme, window::MainWindow};

use super::{
    computer::{files, folder, terminals},
    made_up_git::MadeUpGit,
    made_up_project::{Decisions, MadeUpShelf, Notebook},
    made_up_provider::OneProvider,
};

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

pub struct Bench {
    pub git: Arc<MadeUpGit>,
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
    git: &Arc<MadeUpGit>,
) -> Arc<Project> {
    Arc::new(Project::new(
        folder.into(),
        Parts {
            chats: said.clone(),
            runs: said.3.clone(),
            files,
            changes: decisions.clone(),
            library: Library {
                skills: Arc::new(MadeUpShelf),
                workflows: Arc::new(MadeUpShelf),
            },
            git: git.clone(),
            code: Arc::new(CodeAnalysis::new(folder, None)),
        },
    ))
}

fn startup(
    project: &Arc<Project>,
    state: &SharedState,
    processes: &Processes,
) -> Vec<Arc<dyn Process>> {
    let find_repositories = FindRepositories {
        project: project.clone(),
        state: state.clone(),
    };
    let follow_repositories = FollowRepositories {
        project: project.clone(),
        state: state.clone(),
        watcher: Arc::new(SystemWatcher),
    };
    let read_library = ReadLibrary {
        project: project.clone(),
        state: state.clone(),
    };
    let follow_code = FollowCode {
        project: project.clone(),
        processes: processes.clone(),
        analyse: Arc::new(AnalyseCode {
            project: project.clone(),
            state: state.clone(),
        }),
    };
    vec![
        Arc::new(Broken),
        Arc::new(find_repositories),
        Arc::new(follow_repositories),
        Arc::new(read_library),
        Arc::new(follow_code),
    ]
}

pub fn bench() -> Bench {
    let folder = folder();
    let said = Arc::new(Notebook::default());
    let state = SharedState::default();
    let decisions = Arc::new(Decisions(Mutex::default(), state.clone()));
    let threads = Threads::new().unwrap();
    let files = files(&threads);
    let git = Arc::new(MadeUpGit::default());
    let project = project(folder.path(), files.clone(), &said, &decisions, &git);
    let memory = Arc::new(JsonFile::open(folder.path().join("memory.json")).0);
    let settings = Arc::new(JsonFile::<Settings>::open(folder.path().join("settings.json")).0);
    let provider = OneProvider::new(settings.clone());
    let models = Arc::new(provider.clone());
    let processes = Processes::new(threads.clone());
    let startup = startup(&project, &state, &processes);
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
        startup,
        problems: vec!["a problem".into()],
    };
    Bench {
        git,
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
