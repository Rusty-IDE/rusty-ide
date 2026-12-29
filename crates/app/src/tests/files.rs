use std::{fs, path::Path, sync::Arc, time::Duration};

use tempfile::tempdir;
use tokio::time::timeout;

use crate::{
    files::{self, Files as _, FilesOnDisk},
    processes::{Shown, State},
    Threads,
};

use super::{bench, Drawer};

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
    let files = FilesOnDisk {
        threads: Threads::current(),
        platform: Arc::new(Drawer::default()),
    };
    let list = files.list(folder.path().into()).await.unwrap();
    let names: Vec<_> = list.iter().map(|entry| entry.name.as_str()).collect();
    assert_eq!(names, ["Docs", "src", "a.txt", "picture"]);
    let text = files.read(folder.path().join("a.txt")).await;
    assert_eq!(text.unwrap().text, "hello");
    let picture = files.read(folder.path().join("picture")).await;
    assert_eq!(picture.unwrap_err(), "This file is not text.");
}

#[tokio::test]
async fn what_other_programs_change_is_told_and_shown() {
    let bench = bench(vec![]).await;
    let folder = bench.project.folder().to_owned();
    let mut processes = bench.accounts.processes.shown();
    let watches = |one: &Shown| one.name == "Changed files" && one.state == State::Waiting;
    let started = processes.wait_for(|all| all.iter().any(watches)).await;
    drop(started.unwrap());
    let mut disk = bench.project.disk();
    let file = folder.join("a.txt");
    fs::write(&file, "one").unwrap();
    let is_told = async { while !disk.recv().await.unwrap().has(&file) {} };
    timeout(Duration::from_secs(20), is_told).await.unwrap();

    let editing = bench.documents.open(file.clone());
    let mut shown = editing.shown();
    let is = |text: &'static str| move |shown: &files::Shown| &*shown.text == text;
    drop(shown.wait_for(is("one")).await.unwrap());
    fs::write(&file, "two").unwrap();
    let news = timeout(Duration::from_secs(20), shown.wait_for(is("two"))).await;
    drop(news.unwrap().unwrap());
    assert_eq!(editing.news().as_deref(), Some("two"));
}
