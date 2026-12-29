//! The window with a made-up app behind the interfaces: no core, no network, and no keys.

use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
    time::Duration,
};

use async_trait::async_trait;
use gpui_kit::{
    px, size, test::TestWindowExt as _, AppContext as _, ElementId, SharedString, TestAppContext,
};
use rusty_app::{
    chats::{ChatId, Chats, Heard, Message, SavedChat, Transcript},
    memory::Memory,
    models::{Models, OfferedModels, Provider, SignIn},
    projects::{Place, Project, Projects},
    saved::JsonFile,
    settings::{ChosenModel, Settings},
    startup::{Startup, Step},
    RustyApp, Threads,
};
use tokio::sync::{mpsc::Sender, watch};

use crate::{theme, window::MainWindow};

/// Remembers what was said, and never answers.
#[derive(Default)]
struct Notebook(Mutex<Vec<String>>);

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

/// A step that never works.
struct Broken;

#[async_trait]
impl Step for Broken {
    fn name(&self) -> &'static str {
        "Broken"
    }

    fn limit(&self) -> Duration {
        Duration::from_secs(5)
    }

    async fn run(&self) -> Result<(), String> {
        Err("it is broken".into())
    }
}

struct Bench {
    said: Arc<Notebook>,
    memory: Arc<JsonFile<Memory>>,
    app: RustyApp,
    _folder: tempfile::TempDir,
}

fn bench() -> Bench {
    let folder = tempfile::tempdir().unwrap();
    let said = Arc::new(Notebook::default());
    let project = Project::new("/made/up".into(), said.clone());
    let memory = Arc::new(JsonFile::open(folder.path().join("memory.json")).0);
    let settings = Arc::new(JsonFile::<Settings>::open(folder.path().join("settings.json")).0);
    let app = RustyApp {
        settings,
        memory: memory.clone(),
        models: Arc::new(OneProvider),
        projects: Arc::new(AlwaysOpen(watch::Sender::new(Place::Project(
            project.into(),
        )))),
        startup: Startup::new(vec![Arc::new(Broken)], Threads::new().unwrap()),
        problems: vec!["a problem".into()],
    };
    Bench {
        said,
        memory,
        app,
        _folder: folder,
    }
}

fn open(app: RustyApp, cx: &mut TestAppContext) -> gpui_kit::AnyWindowHandle {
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
fn settle(cx: &TestAppContext) {
    for _ in 0..10 {
        std::thread::sleep(Duration::from_millis(10));
        cx.run_until_parked();
    }
}

#[gpui_kit::test]
fn a_message_goes_to_the_chosen_model(cx: &mut TestAppContext) {
    let bench = bench();
    let model = ChosenModel {
        provider: "made-up".into(),
        name: "large".into(),
        label: "Large".into(),
    };
    let settings = bench.app.settings.clone();
    let window = open(bench.app, cx);
    let write = |cx: &mut TestAppContext| {
        cx.simulate_input(window, "hello");
        window
            .update(cx, |_, window, cx| window.press("enter", cx))
            .unwrap();
        settle(cx);
    };
    // Without a model nothing is sent, and the text stays.
    write(cx);
    assert!(bench.said.0.lock().unwrap().is_empty());
    let edit = |settings: &mut Settings| settings.model = Some(model);
    settings.change(Box::new(edit)).unwrap();
    write(cx);
    assert_eq!(*bench.said.0.lock().unwrap(), ["hellohello to large"]);
}

#[gpui_kit::test]
fn problems_are_shown_until_they_are_put_away(cx: &mut TestAppContext) {
    let window = open(bench().app, cx);
    let problem = ElementId::from(("problem", 0_usize));
    let step = ElementId::from(SharedString::from("put-away-Broken"));
    for id in [problem, step] {
        let mut click = |id: ElementId| {
            let clicked = window.update(cx, |_, window, cx| window.click(id, cx));
            clicked.unwrap();
        };
        click(id.clone());
        settle(cx);
        let is_there = window.update(cx, |_, window, _| window.try_find(id).is_some());
        assert!(!is_there.unwrap());
    }
}

#[gpui_kit::test]
fn the_window_remembers_its_place(cx: &mut TestAppContext) {
    use rusty_app::saved::Saved as _;
    let bench = bench();
    let window = open(bench.app, cx);
    cx.simulate_window_resize(window, size(px(900.), px(700.)));
    settle(cx);
    assert_eq!(bench.memory.now().window, None, "it may still move");
    cx.executor().advance_clock(Duration::from_secs(1));
    settle(cx);
    let place = bench.memory.now().window.unwrap();
    assert_eq!((place.width, place.height), (900., 700.));
}
