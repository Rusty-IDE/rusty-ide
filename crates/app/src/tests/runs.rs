use std::sync::Arc;

use rusty_core::protocol::{Entry, RunOutcome, SavedEntry, ToolOutcome};
use serde_json::json;
use tokio::sync::Notify;

use crate::chats::Steer;

use super::{bench, Turn};

/// A command the agent may not run without asking.
fn risky() -> Turn {
    let command = json!({ "program": "touch", "arguments": ["new.txt"] });
    Turn::Call("run_command", command)
}

fn last_answer(entries: &[SavedEntry]) -> String {
    let answers = entries.iter().rev().find_map(|saved| match &saved.entry {
        Entry::Reply(reply) => Some(reply.text()),
        _ => None,
    });
    answers.unwrap_or_default()
}

#[tokio::test]
async fn a_message_is_answered_and_the_next_one_knows_it() {
    let mut bench = bench(vec![Turn::Say("hello"), Turn::Say("again")]).await;
    bench.say("hi");
    let (outcome, entries) = bench.ends().await;
    assert!(
        matches!(outcome, RunOutcome::Completed { .. }),
        "{outcome:?}"
    );
    assert_eq!(last_answer(&entries), "hello");
    bench.say("and now?");
    assert_eq!(last_answer(&bench.ends().await.1), "again");
    let asked = bench.provider.bodies.lock().unwrap()[1].to_string();
    for earlier in ["hi", "hello", "and now?"] {
        assert!(asked.contains(earlier), "{earlier} in {asked}");
    }
    let chats = bench.project.chats().list().await.unwrap();
    assert_eq!(chats.len(), 1);
    assert_eq!(chats[0].title, "hi");
}

#[tokio::test]
async fn the_chats_are_kept_out_of_git() {
    let bench = bench(vec![]).await;
    let folder = bench.folder.path().join(".rusty");
    assert!(folder.join("chats/chats.db").is_file());
    let ignored = std::fs::read_to_string(folder.join(".gitignore")).unwrap();
    assert!(ignored.contains("\n/*\n"), "{ignored}");
    assert!(!ignored.contains("chats"), "{ignored}");
}

#[tokio::test]
async fn the_user_allows_a_command() {
    let mut bench = bench(vec![risky(), Turn::Say("done")]).await;
    bench.say("make a file");
    let request = bench.asks().await;
    assert_eq!(request.ask().title, "Run this command?");
    assert_eq!(request.ask().details, "touch new.txt");
    let allow = request.ask().choices[0].reply.clone();
    request.answer(allow);
    bench.ends().await;
    assert!(bench.folder.path().join("new.txt").is_file());
}

#[tokio::test]
async fn a_request_that_nobody_answers_is_refused() {
    let mut bench = bench(vec![risky(), Turn::Say("a pity")]).await;
    bench.say("make a file");
    drop(bench.asks().await);
    let (_, entries) = bench.ends().await;
    assert_eq!(last_answer(&entries), "a pity");
    assert!(!bench.folder.path().join("new.txt").exists());
    let failed = |saved: &SavedEntry| {
        matches!(
            &saved.entry,
            Entry::ToolResult {
                outcome: ToolOutcome::Failed { .. },
                ..
            }
        )
    };
    assert!(entries.iter().any(failed), "{entries:?}");
}

#[tokio::test]
async fn a_run_can_be_stopped_while_it_asks() {
    let mut bench = bench(vec![risky()]).await;
    bench.say("make a file");
    let request = bench.asks().await;
    bench.project.chats().steer(bench.chat, Steer::Stop);
    assert_eq!(bench.ends().await.0, RunOutcome::Cancelled);
    assert!(!request.is_open());
}

#[tokio::test]
async fn a_message_joins_the_run_that_works() {
    let go_on = Arc::new(Notify::new());
    let turns = vec![Turn::WaitFor(go_on.clone(), "first"), Turn::Say("both")];
    let mut bench = bench(turns).await;
    bench.say("one");
    while bench.provider.bodies.lock().unwrap().is_empty() {
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    }
    bench.say("two");
    // It is on its way to the run.
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    go_on.notify_one();
    let (_, entries) = bench.ends().await;
    assert_eq!(last_answer(&entries), "both");
    assert_eq!(bench.project.chats().list().await.unwrap().len(), 1);
}
