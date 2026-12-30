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
    models::{Accounts, FollowUsage, Offers, Usages},
    notifications::Notifications,
    processes::{Process, Processes, SignsOfLife},
    projects::{Parts, Place, Project, Projects},
    saved::JsonFile,
    search::Search,
    settings::Settings,
    specs::Specs,
    startup::ReachProviders,
    state::SharedState,
    updates::Updates,
    web_search::SearchKeys,
    RustyApp, Threads,
};
use tokio::sync::watch;

use crate::{theme, window::MainWindow};

use super::{
    computer::{files, folder, terminals, NoInstaller, NoNotifications},
    made_up_git::MadeUpGit,
    made_up_project::{Decisions, MadeUpShelf, Notebook},
    made_up_provider::OneProvider,
    made_up_servers::MadeUpServers,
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
    pub servers: Arc<MadeUpServers>,
    pub memory: Arc<JsonFile<Memory>>,
    pub settings: Arc<JsonFile<Settings>>,
    pub provider: OneProvider,
    pub app: RustyApp,
    pub folder: tempfile::TempDir,
}

type MadeUpParts = (
    Arc<MadeUpGit>,
    Arc<Notebook>,
    Arc<Decisions>,
    Arc<MadeUpServers>,
);

fn project(
    folder: &Path,
    files: Arc<dyn Files>,
    threads: &Threads,
    state: &SharedState,
) -> (Arc<Project>, MadeUpParts) {
    let git = Arc::new(MadeUpGit::default());
    let said = Arc::new(Notebook::default());
    let decisions = Arc::new(Decisions(Mutex::default(), state.clone()));
    let servers = Arc::new(MadeUpServers::default());
    let project = Project::new(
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
            search: Search::new(folder, threads.clone()).unwrap(),
            mcp: servers.clone(),
            git: git.clone(),
            specs: Specs::new(git.clone(), threads.clone()),
            code: Arc::new(CodeAnalysis::new(folder, None)),
        },
    );
    (Arc::new(project), (git, said, decisions, servers))
}

fn startup(
    project: &Arc<Project>,
    state: &SharedState,
    processes: &Processes,
    asks: [Arc<dyn Process>; 2],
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
    let all: [Arc<dyn Process>; 5] = [
        Arc::new(Broken),
        Arc::new(find_repositories),
        Arc::new(follow_repositories),
        Arc::new(read_library),
        Arc::new(follow_code),
    ];
    all.into_iter().chain(asks).collect()
}

/// The accounts, and what looks at them when the app starts.
fn accounts(
    provider: &OneProvider,
    state: &SharedState,
    processes: &Processes,
    settings: &Arc<JsonFile<Settings>>,
    memory: &Arc<JsonFile<Memory>>,
) -> (Accounts, Usages, [Arc<dyn Process>; 2]) {
    let offers = Offers {
        models: Arc::new(provider.clone()),
        state: state.clone(),
        threads: Threads::new().unwrap(),
    };
    let accounts = Accounts::new(offers, processes.clone());
    let usages = Usages::new(&accounts.offers, memory.clone());
    let follow_usage = Arc::new(FollowUsage(usages.clone()));
    let asks = ReachProviders {
        settings: settings.clone(),
        accounts: accounts.clone(),
    };
    (accounts, usages, [Arc::new(asks), follow_usage])
}

fn no_updates(
    accounts: &Accounts,
    settings: &Arc<JsonFile<Settings>>,
    processes: &Processes,
) -> Updates {
    Updates {
        source: None,
        installer: Arc::new(NoInstaller),
        settings: settings.clone(),
        state: accounts.offers.state.clone(),
        processes: processes.clone(),
        threads: accounts.offers.threads.clone(),
        file: PathBuf::new(),
    }
}

fn no_notifications(accounts: &Accounts, settings: &Arc<JsonFile<Settings>>) -> Notifications {
    Notifications {
        notifier: Arc::new(NoNotifications),
        settings: settings.clone(),
        state: accounts.offers.state.clone(),
        threads: accounts.offers.threads.clone(),
    }
}

pub fn bench() -> Bench {
    let folder = folder();
    let (state, threads) = (SharedState::default(), Threads::new().unwrap());
    let files = files(&threads);
    let (project, (git, said, decisions, servers)) =
        project(folder.path(), files.clone(), &threads, &state);
    let memory = Arc::new(JsonFile::open(folder.path().join("memory.json")).0);
    let settings = Arc::new(JsonFile::<Settings>::open(folder.path().join("settings.json")).0);
    let provider = OneProvider::new(settings.clone());
    let processes = Processes::new(threads.clone());
    let account = provider.search_key.clone();
    let (accounts, usages, asks) = accounts(&provider, &state, &processes, &settings, &memory);
    let startup = startup(&project, &state, &processes, asks);
    let app = RustyApp {
        updates: no_updates(&accounts, &settings, &processes),
        notifications: no_notifications(&accounts, &settings),
        terminals: terminals(),
        documents: Documents::new(files, threads.clone()),
        accounts,
        usages,
        search_keys: SearchKeys::new(move |_| account.clone(), threads),
        settings: settings.clone(),
        memory: memory.clone(),
        state,
        models: Arc::new(provider.clone()),
        projects: Arc::new(AlwaysOpen(watch::Sender::new(Place::Project(project)))),
        processes,
        startup,
        problems: vec!["a problem".into()],
    };
    Bench {
        git,
        said,
        decisions,
        servers,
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
