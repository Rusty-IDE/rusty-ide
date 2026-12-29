use std::{
    fs::{self, Permissions},
    os::unix::fs::{symlink, PermissionsExt as _},
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use tempfile::TempDir;

use crate::{tests::Drawer, Threads};

use super::{place_of, Changed, Documents, Editing, Files, FilesOnDisk, Kind, State};

struct Bench {
    folder: TempDir,
    files: Arc<dyn Files>,
    documents: Documents,
}

/// With a file `a` that holds this.
fn bench(text: &str) -> Bench {
    let folder = tempfile::tempdir().unwrap();
    fs::write(folder.path().join("a"), text).unwrap();
    let files = Arc::new(FilesOnDisk {
        threads: Threads::current(),
        platform: Arc::new(Drawer::default()),
    });
    Bench {
        folder,
        documents: Documents::new(files.clone(), Threads::current()),
        files,
    }
}

impl Bench {
    fn path(&self, name: &str) -> PathBuf {
        self.folder.path().join(name)
    }

    fn disk(&self) -> String {
        fs::read_to_string(self.path("a")).unwrap()
    }

    fn write(&self, text: &str) {
        fs::write(self.path("a"), text).unwrap();
    }

    /// Opens `a`, and waits until it is there.
    async fn open(&self) -> Editing {
        let editing = self.documents.open(self.path("a"));
        until(&editing, |state| *state != State::Reading).await;
        editing.news();
        editing
    }
}

async fn until(editing: &Editing, is_so: impl Fn(&State) -> bool) -> State {
    let mut shown = editing.shown();
    let found = shown.wait_for(|shown| is_so(&shown.state));
    let found = tokio::time::timeout(Duration::from_secs(10), found).await;
    let found = found.expect("it comes soon").unwrap();
    found.state.clone()
}

async fn shows(editing: &Editing, text: &str) {
    let mut shown = editing.shown();
    let found = shown.wait_for(|shown| &*shown.text == text);
    let found = tokio::time::timeout(Duration::from_secs(10), found).await;
    drop(found.expect("it comes soon").unwrap());
}

async fn saved(editing: &Editing) {
    until(editing, |state| *state == State::Saved).await;
}

async fn waits(editing: &Editing) {
    until(editing, |state| *state == State::Waits).await;
}

async fn conflict(editing: &Editing) {
    until(editing, |state| *state == State::Conflict).await;
}

#[tokio::test(start_paused = true)]
async fn typing_is_saved_after_a_pause_and_not_before() {
    let bench = bench("one");
    let editing = bench.open().await;
    for text in ["t", "tw", "two"] {
        editing.edit(text);
        tokio::time::sleep(Duration::from_millis(400)).await;
        assert_eq!(bench.disk(), "one");
    }
    waits(&editing).await;
    saved(&editing).await;
    assert_eq!(bench.disk(), "two");
    assert_eq!(editing.news(), None, "the editor has it already");
}

#[tokio::test(start_paused = true)]
async fn closing_and_quitting_save_first() {
    let bench = bench("one");
    let editing = bench.open().await;
    editing.edit("two");
    drop(editing);
    // It waits until the first one is done.
    let again = bench.open().await;
    assert_eq!(&*again.shown().borrow().text, "two");
    again.edit("three");
    bench.documents.end().await;
    assert_eq!(bench.disk(), "three");
}

#[tokio::test]
async fn what_others_write_is_shown_at_once() {
    let bench = bench("one");
    let (first, second) = (bench.open().await, bench.open().await);
    bench.write("theirs");
    bench
        .documents
        .look(&Changed::These([bench.path("a")].into()));
    shows(&first, "theirs").await;
    assert_eq!(first.news().as_deref(), Some("theirs"));
    first.edit("mine");
    first.save();
    waits(&first).await;
    saved(&first).await;
    assert_eq!(second.news().as_deref(), Some("mine"));
    second.edit("second");
    second.save();
    waits(&second).await;
    saved(&second).await;
    assert_eq!(bench.disk(), "second");
}

#[tokio::test]
async fn nobody_loses_a_change_without_a_question() {
    let bench = bench("one");
    let editing = bench.open().await;
    editing.edit("mine");
    bench.write("theirs");
    editing.save();
    conflict(&editing).await;
    editing.edit("still mine");
    assert_eq!(bench.disk(), "theirs");
    assert!(bench.documents.settle(bench.folder.path()).await.is_err());
    editing.keep_mine();
    saved(&editing).await;
    assert_eq!(bench.disk(), "still mine");

    editing.edit("mine again");
    bench.write("theirs again");
    editing.look();
    conflict(&editing).await;
    editing.take_other();
    saved(&editing).await;
    shows(&editing, "theirs again").await;
    assert_eq!(bench.disk(), "theirs again");
}

#[tokio::test]
async fn a_key_in_the_moment_of_a_change_from_outside_is_a_conflict() {
    let bench = bench("one");
    let editing = bench.open().await;
    bench.write("theirs");
    editing.look();
    shows(&editing, "theirs").await;
    // The editor did not take the news yet.
    editing.edit("one!");
    conflict(&editing).await;
    assert_eq!(editing.news().as_deref(), Some("one!"));
    assert_eq!(bench.disk(), "theirs");
}

#[tokio::test]
async fn a_file_that_was_deleted_comes_back_only_when_the_user_wants_it() {
    let bench = bench("one");
    let editing = bench.open().await;
    fs::remove_file(bench.path("a")).unwrap();
    editing.edit("mine");
    editing.save();
    conflict(&editing).await;
    editing.keep_mine();
    saved(&editing).await;
    assert_eq!(bench.disk(), "mine");
    fs::remove_file(bench.path("a")).unwrap();
    editing.look();
    until(&editing, |state| matches!(state, State::NotShown(_))).await;
}

#[tokio::test]
async fn a_failed_save_says_why_and_is_tried_again() {
    let bench = bench("one");
    let editing = bench.open().await;
    let folder = bench.folder.path();
    fs::set_permissions(folder, Permissions::from_mode(0o500)).unwrap();
    editing.edit("two");
    editing.save();
    until(&editing, |state| matches!(state, State::Failed(_))).await;
    fs::set_permissions(folder, Permissions::from_mode(0o700)).unwrap();
    editing.save();
    saved(&editing).await;
    assert_eq!(bench.disk(), "two");
}

#[tokio::test]
async fn links_permissions_and_line_ends_stay() {
    let bench = bench("one\r\ntwo\r\n");
    let link = bench.path("link");
    symlink(bench.path("a"), &link).unwrap();
    fs::set_permissions(bench.path("a"), Permissions::from_mode(0o755)).unwrap();
    let read = bench.files.read(link.clone()).await.unwrap();
    assert_eq!(read.text, "one\ntwo\n");
    let known = Some(read.text.into());
    let saved = bench.files.save(link.clone(), "one\n2\n".into(), known);
    saved.await.unwrap();
    assert_eq!(bench.disk(), "one\r\n2\r\n");
    assert!(link.is_symlink());
    let about = fs::metadata(bench.path("a")).unwrap();
    assert_eq!(about.permissions().mode() & 0o777, 0o755);
}

#[tokio::test]
async fn text_that_would_be_damaged_is_only_shown() {
    let bench = bench("");
    fs::write(bench.path("a"), b"caf\xe9").unwrap();
    let editing = bench.open().await;
    until(&editing, |state| matches!(state, State::ReadOnly(_))).await;
    editing.edit("other");
    assert!(bench.documents.settle(&bench.path("a")).await.is_ok());
    assert_eq!(fs::read(bench.path("a")).unwrap(), b"caf\xe9");
}

#[tokio::test]
async fn files_are_made_and_renamed_but_never_replaced() {
    let bench = bench("one");
    let (new, folder) = (bench.path("deep/b"), bench.path("c"));
    bench.files.create(new.clone(), Kind::File).await.unwrap();
    bench
        .files
        .create(folder.clone(), Kind::Folder)
        .await
        .unwrap();
    for path in [new.clone(), folder.clone()] {
        let why = bench.files.create(path.clone(), Kind::File).await;
        assert!(why.unwrap_err().contains("already"));
        let why = bench.files.rename(bench.path("a"), path).await;
        assert!(why.unwrap_err().contains("already"));
    }
    assert_eq!(bench.disk(), "one");
    let moved = bench.files.rename(new.clone(), folder.join("d"));
    moved.await.unwrap();
    assert!(folder.join("d").is_file() && !new.exists());
    let (a, other_case) = (bench.path("a"), bench.path("A"));
    bench.files.rename(a, other_case).await.unwrap();
}

#[test]
fn a_name_stays_in_its_folder() {
    let folder = Path::new("/project");
    let deep = place_of(folder, " a/b.rs ").unwrap();
    assert_eq!(deep, Path::new("/project/a/b.rs"));
    for name in ["", " ", "..", "a/../../b", "/etc/hosts"] {
        assert!(place_of(folder, name).is_err(), "{name:?}");
    }
}
