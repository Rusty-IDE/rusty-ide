use std::sync::Arc;

use tempfile::TempDir;

use crate::{
    platform::Platform as _,
    processes::SignsOfLife,
    projects::{Place, Projects as _},
    saved::JsonFile,
    settings::{ChosenModel, Settings},
    startup::{self, Needs},
};

use super::{bench, Bench};

#[tokio::test]
async fn a_folder_that_cannot_be_opened_leaves_the_old_project_open() {
    let bench = bench(vec![]).await;
    let missing = bench.folder.path().join("missing");
    let why = bench.projects.open(missing).await.unwrap_err();
    assert!(why.ends_with("is no folder."), "{why}");
    let place = bench.projects.place().borrow().clone();
    assert!(matches!(place, Place::Project(open) if Arc::ptr_eq(&open, &bench.project)));
    let folder = bench.folder.path().canonicalize().unwrap();
    assert_eq!(bench.memory.now().folders, [folder]);
}

fn needs(bench: Bench) -> (TempDir, Needs) {
    let file = bench.folder.path().join("settings.json");
    let needs = Needs {
        settings: Arc::new(JsonFile::<Settings>::open(file).0),
        memory: bench.memory,
        models: bench.models,
        projects: bench.projects,
        keys: bench.drawer.key_store(),
        folder: None,
    };
    (bench.folder, needs)
}

#[tokio::test]
async fn the_startup_opens_the_last_project_and_asks_the_provider() {
    let (_folder, needs) = needs(bench(vec![]).await);
    for process in startup::all(&needs) {
        let ended = process.run(SignsOfLife::default()).await;
        assert_eq!(ended, Ok(()), "{}", process.name());
    }
    // There is no key for this one.
    let model = ChosenModel {
        provider: "mistral".into(),
        name: "m".into(),
        label: "M".into(),
        ..ChosenModel::default()
    };
    let edit = |settings: &mut Settings| settings.model = Some(model);
    needs.settings.change(Box::new(edit)).unwrap();
    let ask_provider = startup::all(&needs).pop().unwrap();
    let why = ask_provider.run(SignsOfLife::default()).await.unwrap_err();
    assert_eq!(why, "Mistral: Enter an API key to see the models.");
}
