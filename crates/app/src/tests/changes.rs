use std::{fs, sync::Arc, time::Duration};

use rusty_core::protocol::{Entry, SavedEntry};
use serde_json::json;

use crate::changes::OpenChanges;

use super::{bench, Bench, Turn};

/// The agent makes `new.txt`, changes `old.txt`, and is done.
async fn changed() -> Bench {
    let read = json!({ "path": "old.txt" });
    let edits = json!({ "changes": [
        { "kind": "create", "path": "new.txt", "text": "new\n" },
        { "kind": "replace", "path": "old.txt", "old_text": "one", "new_text": "two" },
    ] });
    let mut bench = bench(vec![
        Turn::Call("read_file", read),
        Turn::Call("apply_changes", edits),
        Turn::Say("done"),
        Turn::Say("again"),
    ])
    .await;
    fs::write(bench.folder.path().join("old.txt"), "one\n").unwrap();
    bench.say("go");
    bench.ends().await;
    bench
}

impl Bench {
    /// Waits until this many files are open.
    async fn open(&self, files: usize) -> Arc<OpenChanges> {
        let mut state = self.accounts.offers.state.changes();
        let is_so = state.wait_for(|state| {
            let open = state.changes.get(&self.chat);
            open.map_or(0, |open| open.files.len()) == files
        });
        let state = tokio::time::timeout(Duration::from_secs(10), is_so).await;
        let state = state.expect("it comes soon").unwrap();
        state.changes.get(&self.chat).cloned().unwrap_or_default()
    }

    fn text(&self, file: &str) -> Option<String> {
        fs::read_to_string(self.folder.path().join(file)).ok()
    }

    async fn undo(&self, except: &[&str]) -> Result<(), String> {
        let except = except.iter().map(|file| (*file).into()).collect();
        self.project.changes().undo(self.chat, except).await
    }
}

fn is_undone(entries: &[SavedEntry]) -> bool {
    let mut entries = entries.iter();
    entries.any(|saved| matches!(saved.entry, Entry::Undone(_)))
}

#[tokio::test]
async fn undone_files_are_as_before_and_the_chat_says_so() {
    let mut bench = changed().await;
    let open = bench.open(2).await;
    let paths: Vec<_> = open.files.iter().map(|file| file.path.as_str()).collect();
    assert_eq!(paths, ["new.txt", "old.txt"]);
    assert!(open.files[1].patch.ends_with("-one\n+two\n"), "{open:?}");

    bench.undo(&[]).await.unwrap();
    assert_eq!(bench.text("new.txt"), None);
    assert_eq!(bench.text("old.txt").as_deref(), Some("one\n"));
    bench.open(0).await;
    assert!(bench
        .accounts
        .offers
        .state
        .now()
        .undone
        .contains(&bench.chat));
    bench.undo(&[]).await.unwrap_err();

    bench.say("and now?");
    assert!(is_undone(&bench.ends().await.1));
}

#[tokio::test]
async fn a_file_can_be_left_out() {
    let bench = changed().await;
    bench.open(2).await;
    bench.undo(&["new.txt"]).await.unwrap();
    assert_eq!(bench.text("new.txt").as_deref(), Some("new\n"));
    assert_eq!(bench.text("old.txt").as_deref(), Some("one\n"));
}

#[tokio::test]
async fn kept_changes_cannot_be_undone() {
    let bench = changed().await;
    bench.open(2).await;
    bench
        .project
        .changes()
        .keep(bench.chat, vec![])
        .await
        .unwrap();
    bench.open(0).await;
    bench.undo(&[]).await.unwrap_err();
    assert_eq!(bench.text("old.txt").as_deref(), Some("two\n"));
}

#[tokio::test]
async fn the_user_is_warned_before_an_edit_of_somebody_else_is_lost() {
    let bench = changed().await;
    bench.open(2).await;
    fs::write(bench.folder.path().join("old.txt"), "mine\n").unwrap();
    let why = bench.undo(&[]).await.unwrap_err();
    assert!(why.contains("old.txt"), "{why}");
    assert_eq!(bench.text("old.txt").as_deref(), Some("mine\n"));
    assert!(bench.text("new.txt").is_some(), "all files or none");
    // Now it is shown, so the user knows it.
    assert!(bench.open(2).await.files[1].changed_by_others);
    bench.undo(&[]).await.unwrap();
    assert_eq!(bench.text("old.txt").as_deref(), Some("one\n"));
}

#[tokio::test]
async fn an_opened_chat_shows_its_changes_and_the_next_message_ends_them() {
    let mut bench = changed().await;
    bench.open(2).await;
    let chat = bench.chat;
    let state = &bench.accounts.offers.state;
    state.change(|state| drop(state.changes.remove(&chat)));
    bench.project.chats().load(chat).await.unwrap();
    bench.open(2).await;
    bench.say("go on");
    bench.ends().await;
    bench.open(0).await;
}
