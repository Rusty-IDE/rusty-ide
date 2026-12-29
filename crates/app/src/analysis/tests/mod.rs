use std::{
    fs,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use tempfile::TempDir;
use tokio::time::timeout;

use crate::{
    git::tests::made::{empty, git, make},
    processes::{Process as _, SignsOfLife, State},
    projects::{Place, Project, Projects as _},
    state::SharedState,
    tests::{bench, Bench},
};

use super::*;

/// Two files with a test. One uses the other, and has a function that is too deep.
const FILES: [(&str, &str); 4] = [
    ("package.json", r#"{ "name": "shop" }"#),
    ("src/price.ts", "export function price(a: number) {\n  return a;\n}\n"),
    ("src/shop.ts", "import { price } from './price';\nexport function shop(a: number) {\n  if (a) { for (;;) { if (a > 1) { while (a) { if (a > 2) { if (price(a)) { return 1; } } } } } }\n  return 2;\n}\n"),
    ("src/price.test.ts", "import { price } from './price';\ntest('price', () => { price(1); });\n"),
];

fn shop(folder: &Path) {
    make(folder);
    fs::create_dir_all(folder.join("src")).unwrap();
    for (path, text) in FILES {
        fs::write(folder.join(path), text).unwrap();
    }
    git(folder, "add .");
    git(folder, "commit -q -m shop");
}

async fn open(folder: &Path) -> (Bench, Arc<Project>) {
    let bench = bench(vec![]).await;
    bench.projects.open(folder.into()).await.unwrap();
    let place = bench.projects.place().borrow().clone();
    match place {
        Place::Project(project) => (bench, project),
        _ => panic!("it is open"),
    }
}

async fn until(project: &Project, is_so: impl Fn(&Done) -> bool) -> Done {
    let mut done = project.analyses().changes();
    let news = timeout(Duration::from_secs(30), done.wait_for(|all| is_so(all))).await;
    let news = news.map(|news| news.is_ok());
    assert_eq!(news, Ok(true));
    project.analyses().now()
}

async fn workspace() -> (TempDir, PathBuf, Bench, Arc<Project>) {
    let (folder, path) = empty();
    shop(&path.join("one"));
    shop(&path.join("group/two"));
    git(&path.join("one"), "worktree add -q ../copy");
    let (bench, project) = open(&path).await;
    (folder, path, bench, project)
}

fn paths(analysis: &Analysis) -> Vec<&str> {
    analysis.files.iter().map(|file| &*file.path).collect()
}

#[tokio::test]
async fn every_repository_is_analysed_and_again_when_its_code_changes() {
    let (_folder, path, _bench, project) = workspace().await;
    let (one, two) = (path.join("one"), path.join("group/two"));
    let all = until(&project, |all| all.len() == 2).await;
    // The worktree is not there.
    assert_eq!(all.keys().collect::<Vec<_>>(), [&two, &one]);
    let first = &all[&one];
    let names = ["src/price.test.ts", "src/price.ts", "src/shop.ts"];
    assert_eq!(paths(first), names);
    assert_eq!(first.without_history, None);
    let (price, shop) = (&first.files[1], &first.files[2]);
    assert_eq!((price.users, shop.users), (2, 0));
    assert!(first.files[0].is_test && price.changes.is_some());
    assert!(!shop.findings.is_empty());
    assert!(
        shop.score.as_ref().unwrap().maintainability.score
            < price.score.as_ref().unwrap().maintainability.score
    );

    fs::write(one.join("src/new.ts"), "export const a = 1;\n").unwrap();
    let later = until(&project, |all| all[&one].files.len() == 4).await;
    assert!(later[&one].file("src/new.ts").is_some());
    // Nothing was done there.
    assert!(Arc::ptr_eq(&later[&two], &all[&two]));
}

#[tokio::test]
async fn what_did_not_change_is_not_measured_again_after_a_new_start() {
    let (_folder, path, _bench, project) = workspace().await;
    let one = path.join("one");
    until(&project, |all| all.len() == 2).await;
    let data = path.join("data");
    let start = || AnalyseCode::new(project.clone(), SharedState::default(), Some(&data));
    start().run(SignsOfLife::default()).await.unwrap();
    assert_eq!(
        fs::read_dir(data.join("analyses"))
            .map(Iterator::count)
            .ok(),
        None
    );

    // Forgets everything, as a new start does.
    project.analyses().only(&[].into());
    assert!(project.analyses().ask_for([one.clone()]));
    start().run(SignsOfLife::default()).await.unwrap();
    let kept = keep::Kept(data.join("analyses"));
    let mut last = kept.read(&one).unwrap();
    assert_eq!(Some(&last), project.analyses().of(&one).as_deref());

    // Another number shows where the measurements come from.
    for file in &mut last.files {
        file.metrics = file.metrics.take().map(|metrics| {
            let mut metrics = Arc::unwrap_or_clone(metrics);
            metrics.nloc = 77;
            Arc::new(metrics)
        });
    }
    kept.write(&one, &last).unwrap();
    fs::write(one.join("src/shop.ts"), "export const b = 1;\n").unwrap();
    project.analyses().only(&[].into());
    assert!(project.analyses().ask_for([one.clone()]));
    start().run(SignsOfLife::default()).await.unwrap();
    let now = project.analyses().of(&one).unwrap();
    let lines = now
        .files
        .iter()
        .map(|file| file.metrics.as_ref().unwrap().nloc);
    assert_eq!(lines.collect::<Vec<_>>(), [77, 77, 1]);

    let damaged = fs::read_dir(data.join("analyses")).unwrap().next().unwrap();
    fs::write(damaged.unwrap().path(), "{ half").unwrap();
    assert_eq!(kept.read(&one), None);
}

#[tokio::test]
async fn a_repository_without_commits_is_measured_and_a_missing_one_holds_up_no_other() {
    let (_folder, path) = empty();
    git(&path, "init -q new");
    fs::write(path.join("new/a.py"), "def a():\n    return 1\n").unwrap();
    let (bench, project) = open(&path).await;
    let new = path.join("new");
    let all = until(&project, |all| all.contains_key(&new)).await;
    assert_eq!(paths(&all[&new]), ["a.py"]);
    assert!(all[&new].files[0].score.is_some());

    bench.accounts.processes.stop("Changes in the code");
    let mut shown = bench.accounts.processes.shown();
    let ended = |all: &Vec<crate::processes::Shown>| {
        let mut all = all.iter();
        all.any(|one| one.name == "Code analysis" && one.state == State::Done)
    };
    timeout(Duration::from_secs(10), shown.wait_for(ended))
        .await
        .unwrap()
        .unwrap();
    let analyse = AnalyseCode::new(project.clone(), SharedState::default(), None);
    let missing = path.join("a missing one");
    assert!(project.analyses().ask_for([missing.clone(), new.clone()]));
    let why = analyse.run(SignsOfLife::default()).await.unwrap_err();
    assert!(why.starts_with("a missing one: "), "{why}");
    // It is tried again.
    assert!(project.analyses().ask_for([]));
}

#[test]
fn one_that_was_stopped_waits_and_does_not_start_by_itself() {
    let analyses = Analyses::default();
    let names = ["a", "b", "c"].map(PathBuf::from);
    assert!(!analyses.ask_for([]));
    assert!(analyses.ask_for(names.clone()));
    analyses.begin();
    assert_eq!(analyses.next(Some(&names[1])), Some((names[1].clone(), 2)));
    // Stopped here. A change does not start it again.
    assert!(!analyses.ask_for([names[0].clone()]));
    analyses.begin();
    for (one, waiting) in names.iter().zip([2, 1, 0]) {
        assert_eq!(analyses.next(None), Some((one.clone(), waiting)));
    }
    assert_eq!(analyses.next(None), None);
    assert!(analyses.ask_for([names[0].clone()]));
}

#[test]
fn only_code_and_what_decides_imports_matters() {
    for path in [
        "src/a.rs",
        "a.kt",
        "b/Cargo.toml",
        "tsconfig.base.json",
        "src",
        "x.h",
    ] {
        assert!(languages::matters(Path::new(path)), "{path}");
    }
    for path in [
        "README.md",
        "target/debug/a.rs",
        ".git/index.lock",
        ".rusty/chats/a.db",
        "a.json",
    ] {
        assert!(!languages::matters(Path::new(path)), "{path}");
    }
}
