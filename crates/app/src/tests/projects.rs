use std::sync::Arc;

use crate::{
    models::ChosenModel,
    platform::Platform as _,
    processes::SignsOfLife,
    projects::{Place, Projects as _},
    settings::Settings,
    startup,
};

use super::{bench, conversation::app};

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

#[tokio::test]
async fn the_startup_opens_the_last_project_and_asks_the_provider() {
    let bench = bench(vec![]).await;
    let app = app(&bench);
    let all = || startup::all(&app, bench.drawer.key_store(), None);
    // The others follow something for as long as the app runs.
    let end_by_themselves = all()
        .into_iter()
        .filter(|process| process.patience().is_some());
    for process in end_by_themselves {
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
    let edit = |settings: &mut Settings| settings.model = Some(model.into());
    app.settings.change(Box::new(edit)).unwrap();
    let ask_provider = all().swap_remove(2);
    let why = ask_provider.run(SignsOfLife::default()).await.unwrap_err();
    assert_eq!(why, "Mistral: You are not signed in.");
}
