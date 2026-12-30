//! What the user wishes for besides the text, and what becomes of it.

use std::{fs, sync::Arc, time::Duration};

use rusty_core::protocol::RunOutcome;
use serde_json::json;

use crate::{
    changes::{OpenChanges, Stage},
    chats::{Conversation, GoalWish, Line, LineState, Mode, Wish, WorkflowWish},
};

use super::{
    bench,
    conversation::{app, until},
    Bench, Turn,
};

const RELEASE: &str = "\
# Release
Carefully.

## Check
Look at it.
- done when: `true`

## Publish
Do it.
- ask me
";

fn only(mode: Mode) -> Wish {
    Wish {
        mode,
        ..Wish::default()
    }
}

/// The agent changes `old.txt`.
fn change() -> Vec<Turn> {
    let edits = json!({ "changes": [
        { "kind": "replace", "path": "old.txt", "old_text": "one", "new_text": "two" },
        { "kind": "create", "path": "new.txt", "text": "new\n" },
    ] });
    vec![
        Turn::Call("read_file", json!({ "path": "old.txt" })),
        Turn::Call("apply_changes", edits),
        Turn::Say("done"),
    ]
}

impl Bench {
    fn write(&self, file: &str, text: &str) {
        let file = self.folder.path().join(file);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    }

    fn read(&self, file: &str) -> Option<String> {
        fs::read_to_string(self.folder.path().join(file)).ok()
    }

    /// Waits for drafts.
    async fn drafts(&self) -> Arc<OpenChanges> {
        let mut state = self.accounts.offers.state.changes();
        let state = state.wait_for(|state| state.changes.contains_key(&self.chat));
        let state = tokio::time::timeout(Duration::from_secs(10), state).await;
        let open = state.expect("they come soon").unwrap().changes[&self.chat].clone();
        assert_eq!(open.stage, Stage::Drafts);
        open
    }

    async fn drafted() -> Self {
        let mut bench = bench(change()).await;
        bench.write("old.txt", "one\n");
        bench.wish("go", only(Mode::Virtual));
        bench.ends().await;
        bench
    }

    /// The same chat, opened again.
    async fn opened(&self) -> Conversation {
        let chats = self.project.chats().clone();
        let mut app = app(self);
        app.state = self.accounts.offers.state.clone();
        let (mut chat, _) = Conversation::new(self.chat, chats.clone(), &app);
        chat.show(chats.load(self.chat).await);
        chat
    }
}

fn short(lines: &[Line]) -> Vec<(&str, LineState)> {
    let lines = lines.iter();
    lines.map(|line| (&line.text[..], line.state)).collect()
}

#[tokio::test]
async fn drafts_are_written_only_when_they_are_kept() {
    let bench = Bench::drafted().await;
    assert_eq!(bench.drafts().await.files.len(), 2);
    assert_eq!(bench.read("old.txt").as_deref(), Some("one\n"));
    assert_eq!(bench.read("new.txt"), None);
    bench
        .project
        .changes()
        .keep(bench.chat, vec![])
        .await
        .unwrap();
    assert_eq!(bench.read("old.txt").as_deref(), Some("two\n"));
    assert_eq!(bench.read("new.txt").as_deref(), Some("new\n"));
    assert!(bench.accounts.offers.state.now().changes.is_empty());
}

#[tokio::test]
async fn discarded_drafts_leave_the_project_alone() {
    let bench = Bench::drafted().await;
    bench.drafts().await;
    bench.write("old.txt", "mine\n");
    bench
        .project
        .changes()
        .undo(bench.chat, vec![])
        .await
        .unwrap();
    assert_eq!(bench.read("old.txt").as_deref(), Some("mine\n"));
    assert_eq!(bench.read("new.txt"), None);
    assert!(bench.accounts.offers.state.now().changes.is_empty());
}

#[tokio::test]
async fn a_draft_never_takes_the_place_of_an_edit_the_user_was_not_asked_about() {
    let bench = Bench::drafted().await;
    bench.drafts().await;
    bench.write("old.txt", "mine\n");
    let changes = bench.project.changes();
    let why = changes.keep(bench.chat, vec![]).await.unwrap_err();
    assert!(why.contains("old.txt"), "{why}");
    assert_eq!(bench.read("old.txt").as_deref(), Some("mine\n"));
    assert_eq!(bench.read("new.txt"), None, "all files or none");
    // Now the user sees it, and leaves this file out.
    let open = bench.drafts().await;
    assert!(open.files.iter().any(|file| file.changed_by_others));
    let except = vec!["old.txt".into()];
    changes.keep(bench.chat, except).await.unwrap();
    assert_eq!(bench.read("old.txt").as_deref(), Some("mine\n"));
    assert_eq!(bench.read("new.txt").as_deref(), Some("new\n"));
}

#[tokio::test]
async fn a_chat_with_drafts_is_opened_in_its_mode_and_stays_in_it() {
    let bench = Bench::drafted().await;
    bench.drafts().await;
    let mut chat = bench.opened().await;
    assert_eq!(chat.wish.mode, Mode::Virtual);
    assert_eq!(chat.why_not(&only(Mode::Virtual)), None);
    chat.wish.mode = Mode::Work;
    chat.say("go on".into()).unwrap_err();
    assert!(!chat.is_working(), "nothing was sent");
}

#[tokio::test]
async fn a_plan_changes_nothing_and_has_a_task_list() {
    let tasks = json!({ "tasks": [
        { "text": "Look", "state": "done" },
        { "text": "Build", "state": "open" },
    ] });
    let turns = vec![Turn::Call("task_list", tasks), Turn::Say("a plan")];
    let mut bench = bench(turns).await;
    bench.wish("plan it", only(Mode::Plan));
    let outcome = bench.ends().await.0;
    // An open task is what somebody does later, so it holds up nothing.
    assert!(matches!(outcome, RunOutcome::Completed { .. }));
    let asked = bench.provider.bodies.lock().unwrap()[0].to_string();
    assert!(!asked.contains("\"apply_changes\""), "{asked}");
    let chat = bench.opened().await;
    assert_eq!(chat.wish.mode, Mode::Plan);
    let expected = [("Look", LineState::Done), ("Build", LineState::Open)];
    assert_eq!(short(&chat.work().tasks()), expected);
}

#[tokio::test]
async fn the_user_picks_a_workflow_and_says_what_is_wrong_with_a_step() {
    let step = |number: u32| {
        let report = json!({ "step": number, "action": "done", "text": "it is so" });
        Turn::Call("workflow_step", report)
    };
    let turns = vec![step(1), step(2), Turn::Say("a pity")];
    let bench = bench(turns).await;
    bench.write(".rusty/workflows/release.md", RELEASE);
    let chats = bench.project.chats().clone();
    let (mut chat, mut heard) = Conversation::new(bench.chat, chats, &app(&bench));
    chat.wish.workflow = Some(WorkflowWish::Start("release".into()));
    chat.wish.mode = Mode::Plan;
    chat.say("go".into()).unwrap_err();
    chat.wish.mode = Mode::Work;
    chat.say("go".into()).unwrap();
    until(&mut chat, &mut heard, |chat| chat.asks().is_some()).await;
    let ask = chat.asks().unwrap();
    assert_eq!(ask.title, "Run this command?", "the check of the step");
    chat.pick(0);
    until(&mut chat, &mut heard, |chat| chat.asks().is_some()).await;
    assert_eq!(chat.wish, Wish::default(), "it came true");
    let workflow = chat.work().workflow().unwrap();
    let expected = [("Check", LineState::Done), ("Publish", LineState::Started)];
    assert_eq!(short(&workflow.steps), expected);
    assert!(chat.asks().unwrap().or_write.is_some());

    chat.say("the title is wrong".into()).unwrap();
    until(&mut chat, &mut heard, |chat| {
        !chat.is_working() || chat.asks().is_some()
    })
    .await;
    let asked = bench.provider.bodies.lock().unwrap();
    assert!(asked[2].to_string().contains("the title is wrong"));
    assert!(chat.work().workflow().unwrap().is_open);
}

#[tokio::test]
async fn a_goal_is_set_with_a_command_and_kept_when_it_does_not_fit() {
    let bench = bench(vec![
        Turn::Say("done"),
        Turn::Say("no form"),
        Turn::Say("x"),
    ])
    .await;
    let chats = bench.project.chats().clone();
    let (mut chat, mut heard) = Conversation::new(bench.chat, chats, &app(&bench));
    chat.say("/goal".into()).unwrap_err();
    chat.wish.mode = Mode::Plan;
    let why = chat.say("/goal all tests pass".into()).unwrap_err();
    assert!(why.contains("Plan only"), "{why}");
    assert!(chat.items().is_empty(), "nothing was sent");

    chat.wish.mode = Mode::Work;
    chat.say("/goal all tests pass".into()).unwrap();
    chat.say("/goal another".into()).unwrap_err();
    until(&mut chat, &mut heard, |chat| chat.work().goal().is_some()).await;
    let goal = chat.work().goal().unwrap();
    assert_eq!(goal.text, "all tests pass");
    assert!(goal.is_open);
    chat.stop();
    until(&mut chat, &mut heard, |chat| !chat.is_working()).await;

    let start = Some(WorkflowWish::Start("release".into()));
    let mut wish = Wish {
        workflow: start,
        ..Wish::default()
    };
    assert!(chat.why_not(&wish).is_some(), "not both");
    wish.goal = Some(GoalWish::GiveUp);
    assert_eq!(chat.why_not(&wish), None);
}

#[tokio::test]
async fn a_question_to_investigate_opens_the_skill_for_it() {
    let bench = bench(vec![Turn::Say("because")]).await;
    let chats = bench.project.chats().clone();
    let (mut chat, mut heard) = Conversation::new(bench.chat, chats, &app(&bench));
    chat.say("/investigate why is it slow?".into()).unwrap();
    until(&mut chat, &mut heard, |chat| !chat.is_working()).await;
    assert_eq!(chat.work().skill(), "investigation");
    let asked = bench.provider.bodies.lock().unwrap()[0].to_string();
    assert!(asked.contains("why is it slow?"));
    assert!(!asked.contains("/investigate"));
}
