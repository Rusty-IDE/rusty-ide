use std::{fs, path::Path, sync::Arc};

use tempfile::tempdir;

use crate::{
    files::{Files as _, FilesOnDisk},
    processes::{Process as _, SignsOfLife},
    projects::{repositories::FindRepositories, Project},
    state::SharedState,
    Threads,
};

use super::bench;

fn make(folder: &Path, folders: &[&str]) {
    for name in folders {
        fs::create_dir_all(folder.join(name)).unwrap();
    }
}

#[tokio::test]
async fn a_folder_is_listed_with_its_folders_first() {
    let folder = tempdir().unwrap();
    make(folder.path(), &["src", ".git", "Docs"]);
    fs::write(folder.path().join("a.txt"), "hello").unwrap();
    fs::write(folder.path().join("picture"), [1, 0, 2]).unwrap();
    let files = FilesOnDisk(Threads::current());
    let list = files.list(folder.path().into()).await.unwrap();
    let names: Vec<_> = list.iter().map(|entry| entry.name.as_str()).collect();
    assert_eq!(names, ["Docs", "src", "a.txt", "picture"]);
    let text = files.read(folder.path().join("a.txt")).await;
    assert_eq!(text, Ok("hello".into()));
    let picture = files.read(folder.path().join("picture")).await;
    assert_eq!(picture, Err("This file is not text.".into()));
}

#[tokio::test]
async fn repositories_are_found_inside_each_other_but_not_in_downloads() {
    let folder = tempdir().unwrap();
    let repositories = ["one/.git", "one/deep/two/.git", "node_modules/x/.git"];
    make(folder.path(), &repositories);
    make(folder.path(), &["three", ".hidden/.git"]);
    // A worktree has a file.
    fs::write(folder.path().join("three/.git"), "gitdir: elsewhere").unwrap();

    let bench = bench(vec![]).await;
    let project = Arc::new(Project::new(
        folder.path().into(),
        bench.project.chats().clone(),
        bench.project.files().clone(),
        bench.project.changes().clone(),
    ));
    let state = SharedState::default();
    let process = FindRepositories {
        project: project.clone(),
        state: state.clone(),
    };
    process.run(SignsOfLife::default()).await.unwrap();
    let found = ["one", "one/deep/two", "three"].map(|name| folder.path().join(name));
    assert_eq!(*project.repositories().borrow(), found);

    // The first one is selected, but not in place of what the user picked.
    let selected = || state.changes().borrow().repository.clone();
    assert_eq!(selected().as_ref(), Some(&found[0]));
    state.change(|state| state.repository = Some(found[2].clone()));
    process.run(SignsOfLife::default()).await.unwrap();
    assert_eq!(selected().as_ref(), Some(&found[2]));
}
