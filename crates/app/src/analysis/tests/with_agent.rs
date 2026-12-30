//! The agent asks what the analysis knows, and is told when it leaves code worse.

use rusty_core::protocol::Entry;
use serde_json::json;

use crate::tests::Turn;

use super::{
    answers::{has, DEEP},
    *,
};

#[tokio::test]
async fn an_agent_that_makes_code_worse_is_told_once() {
    let deep = DEEP.repeat(4);
    let edits =
        json!({ "changes": [{ "kind": "create", "path": "one/src/deep.ts", "text": deep }] });
    let asks = json!({ "paths": ["one/src/price.ts"] });
    let mut bench = bench(vec![
        Turn::Call("repo_context", asks),
        Turn::Call("apply_changes", edits),
        Turn::Say("done"),
        Turn::Say("it has to be like this"),
    ])
    .await;
    shop(&bench.project.folder().join("one"));
    let mut known = bench.project.repositories().changes();
    let found = timeout(
        Duration::from_secs(10),
        known.wait_for(|all| !all.is_empty()),
    );
    assert!(found.await.is_ok_and(|found| found.is_ok()));
    bench.say("go");
    let (_, entries) = bench.ends().await;
    let replies = entries
        .iter()
        .filter(|saved| matches!(saved.entry, Entry::Reply(_)));
    assert_eq!(replies.count(), 4);
    let bodies = bench.provider.bodies.lock().unwrap();
    has(&bodies[1].to_string(), &["Used by: 2 files"]);
    has(&bodies[3].to_string(), &["Code health: ", "a new file"]);
}
