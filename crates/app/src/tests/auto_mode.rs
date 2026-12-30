//! What Auto mode answers, and what it leaves to the user.

use std::fs;

use serde_json::json;
use tokio::sync::mpsc::Receiver;

use crate::{
    chats::{Conversation, Heard, Item, WorkflowWish},
    models::{ChosenModel, PickedModel},
    saved::Saved,
    settings::Settings,
};

use super::{
    bench,
    conversation::{app, until},
    Bench, Turn,
};

fn touch(file: &str) -> Turn {
    let command = json!({ "program": "touch", "arguments": [file] });
    Turn::Call("run_command", command)
}

impl Bench {
    /// Turns it on when it is off, and off when it is on.
    fn switch_auto_mode(&self) {
        let edit = |settings: &mut Settings| settings.auto_mode = !settings.auto_mode;
        self.settings.change(Box::new(edit)).unwrap();
    }

    fn has(&self, file: &str) -> bool {
        self.folder.path().join(file).is_file()
    }

    fn ready(&self) -> (Conversation, Receiver<Heard>) {
        let mut app = app(self);
        app.settings = self.settings.clone();
        let model = |settings: &mut Settings| {
            settings.model = Some(PickedModel::One(ChosenModel {
                provider: "openrouter".into(),
                name: "large".into(),
                ..ChosenModel::default()
            }));
        };
        app.settings.change(Box::new(model)).unwrap();
        Conversation::new(self.chat, self.project.chats().clone(), &app)
    }
}

/// Sends a message, and waits until the user is asked or the run is over.
async fn go(chat: &mut Conversation, heard: &mut Receiver<Heard>) {
    chat.say("go".into()).unwrap();
    goes_on(chat, heard).await;
}

async fn goes_on(chat: &mut Conversation, heard: &mut Receiver<Heard>) {
    until(chat, heard, |chat| {
        chat.asks().is_some() || !chat.is_working()
    })
    .await;
}

fn notes(chat: &Conversation) -> Vec<&str> {
    let items = chat.items().iter();
    let notes = items.filter_map(|item| match item {
        Item::Note(text) => Some(text.as_str()),
        _ => None,
    });
    notes.collect()
}

#[tokio::test]
async fn it_allows_commands_and_tells_so_until_it_is_off() {
    let turns = vec![
        touch("a"),
        Turn::Say("done"),
        touch("a"),
        Turn::Say("a pity"),
    ];
    let bench = bench(turns).await;
    let (mut chat, mut heard) = bench.ready();
    bench.switch_auto_mode();
    go(&mut chat, &mut heard).await;
    assert!(!chat.is_working(), "{:?}", chat.asks());
    assert!(bench.has("a"));
    assert_eq!(notes(&chat), ["Auto mode allowed touch a"]);

    // It said yes only once, so the same command is asked about now.
    bench.switch_auto_mode();
    go(&mut chat, &mut heard).await;
    assert_eq!(chat.asks().unwrap().details, "touch a");
}

#[tokio::test]
async fn turning_it_on_answers_what_waits() {
    let bench = bench(vec![touch("a"), Turn::Say("done")]).await;
    let (mut chat, mut heard) = bench.ready();
    go(&mut chat, &mut heard).await;
    assert!(chat.asks().is_some());
    bench.switch_auto_mode();
    until(&mut chat, &mut heard, |chat| !chat.is_working()).await;
    assert!(chat.asks().is_none());
    assert!(bench.has("a"));
}

#[tokio::test]
async fn it_takes_the_recommended_answer_and_the_agent_knows() {
    let offered = |answer: &str| json!({ "answer": answer, "why": "so" });
    let question = json!({
        "question": "Which colour?", "recommended": offered("Red"), "others": [offered("Blue")],
    });
    let bench = bench(vec![Turn::Call("ask_user", question), Turn::Say("done")]).await;
    let (mut chat, mut heard) = bench.ready();
    bench.switch_auto_mode();
    go(&mut chat, &mut heard).await;
    assert_eq!(notes(&chat), ["Which colour?\nAuto mode answered: Red"]);
    let asked = bench.provider.bodies.lock().unwrap()[1].to_string();
    assert!(asked.contains("the user has not seen the question"));
}

#[tokio::test]
async fn it_allows_risky_changes() {
    let edits = json!({ "changes": [
        { "kind": "replace", "path": ".env", "old_text": "one", "new_text": "two" },
    ] });
    let turns = vec![
        Turn::Call("read_file", json!({ "path": ".env" })),
        Turn::Call("apply_changes", edits),
        Turn::Say("done"),
    ];
    let bench = bench(turns).await;
    let file = bench.folder.path().join(".env");
    fs::write(&file, "one\n").unwrap();
    let (mut chat, mut heard) = bench.ready();
    bench.switch_auto_mode();
    go(&mut chat, &mut heard).await;
    assert_eq!(fs::read_to_string(file).unwrap(), "two\n");
    let expected = "Auto mode allowed a risky change of .env";
    assert!(notes(&chat).contains(&expected), "{:?}", notes(&chat));
}

#[tokio::test]
async fn it_leaves_the_step_of_a_workflow_to_the_user() {
    let done = json!({ "step": 1, "action": "done", "text": "it is so" });
    let turns = vec![Turn::Call("workflow_step", done), Turn::Say("a pity")];
    let bench = bench(turns).await;
    let workflows = bench.folder.path().join(".rusty/workflows");
    fs::create_dir_all(&workflows).unwrap();
    let text = "# Release\nCarefully.\n\n## Publish\nDo it.\n- ask me\n";
    fs::write(workflows.join("release.md"), text).unwrap();
    let (mut chat, mut heard) = bench.ready();
    bench.switch_auto_mode();
    chat.wish.workflow = Some(WorkflowWish::Start("release".into()));
    go(&mut chat, &mut heard).await;
    let title = &chat.asks().expect("the user is asked").title;
    assert_eq!(title, "Is the step “Publish” done?");
    assert!(notes(&chat).is_empty());
}
