use rusty_core::protocol::{
    CallId, CheckName, Entry, EntryNumber, LiveEvent, MessagePart, Reason, Reply, ReplyEvent,
    ReplyPart, RunOutcome, SavedEntry, StopReason, Timestamp, ToolArguments, ToolCallRequest,
    ToolOutcome, Update, Usage, UserMessage,
};
use serde_json::json;

use super::{said_with, Change, Item, ToolState, Transcript};

fn call(id: &str) -> ToolCallRequest {
    ToolCallRequest {
        call: CallId(id.into()),
        name: "read_file".into(),
        arguments: ToolArguments::Json(json!({ "lines": 3, "path": "a.txt" })),
    }
}

fn result(id: &str) -> Entry {
    Entry::ToolResult {
        call: CallId(id.into()),
        outcome: ToolOutcome::Done {
            text: "one".into(),
            facts: vec![],
        },
    }
}

fn saved(entries: Vec<Entry>) -> Vec<SavedEntry> {
    let numbered = (1..).zip(entries).map(|(number, entry)| SavedEntry {
        number: EntryNumber(number),
        at: Timestamp::default(),
        run: None,
        entry,
    });
    numbered.collect()
}

fn hear(chat: &mut Transcript, event: ReplyEvent) -> Vec<Change> {
    chat.hear(&Update::Live(LiveEvent::Reply(event)))
}

fn write(chat: &mut Transcript, text: &str) -> Vec<Change> {
    hear(chat, ReplyEvent::Text(text.into()))
}

fn state(chat: &Transcript, place: usize) -> ToolState {
    match &chat.items()[place] {
        Item::Tool(tool) => tool.state,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_saved_chat_shows_what_was_said_and_done() {
    let reply = Reply {
        parts: vec![
            ReplyPart::Text("I look.".into()),
            ReplyPart::ToolCall(call("1")),
        ],
        stop: StopReason::ToolCalls,
        usage: Usage::default(),
        keep: None,
    };
    let question = UserMessage {
        parts: vec![MessagePart::Text("What is in it?".into())],
    };
    let entries = saved(vec![
        Entry::User(question),
        Entry::Reply(reply),
        result("1"),
    ]);
    let chat = Transcript::saved(&entries);
    assert_eq!(chat.items()[0], Item::User("What is in it?".into()));
    assert_eq!(chat.items()[1], Item::Answer("I look.".into()));
    let Item::Tool(tool) = &chat.items()[2] else {
        panic!("{:?}", chat.items());
    };
    assert_eq!(
        (tool.about.as_str(), tool.output.as_str()),
        ("a.txt", "one")
    );
    assert_eq!(tool.state, ToolState::Done);
}

#[test]
fn text_grows_in_one_answer_until_something_else_comes() {
    let mut chat = Transcript::default();
    chat.add(Item::User("hi".into()));
    assert_eq!(write(&mut chat, "He"), [Change::Added]);
    assert_eq!(write(&mut chat, "llo"), [Change::Grew(1, "llo".into())]);
    hear(&mut chat, ReplyEvent::ToolCallReady(call("1")));
    assert_eq!(write(&mut chat, "Then"), [Change::Added]);
    assert_eq!(chat.items()[1], Item::Answer("Hello".into()));
}

#[test]
fn a_reply_that_begins_again_replaces_itself_but_not_the_user() {
    let mut chat = Transcript::default();
    chat.add(Item::User("one".into()));
    let mut chat = Transcript {
        reply: 1,
        items: chat.items,
    };
    write(&mut chat, "wrong");
    chat.add(Item::User("two".into()));
    let reason = Reason::new("the connection was lost");
    let changes = hear(&mut chat, ReplyEvent::Restarted { reason });
    assert_eq!(changes, [Change::CutFrom(1), Change::Added]);
    write(&mut chat, "right");
    let expected = [
        Item::User("one".into()),
        Item::User("two".into()),
        Item::Answer("right".into()),
    ];
    assert_eq!(chat.items(), expected);
}

#[test]
fn the_end_settles_every_tool() {
    let mut chat = Transcript::default();
    for id in ["1", "2"] {
        hear(&mut chat, ReplyEvent::ToolCallReady(call(id)));
    }
    let entries = saved(vec![result("1")]);
    let changes = chat.over(&RunOutcome::Cancelled, &entries);
    let expected = [Change::Changed(0), Change::Changed(1), Change::Added];
    assert_eq!(changes, expected);
    assert_eq!(state(&chat, 0), ToolState::Done);
    assert_eq!(state(&chat, 1), ToolState::Failed);
    assert_eq!(chat.items()[2], Item::Note("Stopped.".into()));
}

#[test]
fn an_id_that_is_used_again_belongs_to_the_newest_tool() {
    let mut chat = Transcript::default();
    for _ in 0..2 {
        hear(&mut chat, ReplyEvent::ToolCallReady(call("same")));
    }
    let output = LiveEvent::ToolOutput {
        call: CallId("same".into()),
        text: "new".into(),
    };
    assert_eq!(chat.hear(&Update::Live(output)), [Change::Changed(1)]);
}

#[test]
fn a_long_output_keeps_its_end() {
    let mut chat = Transcript::default();
    hear(&mut chat, ReplyEvent::ToolCallReady(call("1")));
    for text in ["é".repeat(15_000), "end".into()] {
        let call = CallId("1".into());
        chat.hear(&Update::Live(LiveEvent::ToolOutput { call, text }));
    }
    let Item::Tool(tool) = &chat.items()[0] else {
        panic!("{:?}", chat.items());
    };
    assert!(tool.output.len() <= 20_000 && tool.output.ends_with("éend"));
}

#[test]
fn a_tool_says_what_it_works_on() {
    let said = |arguments| super::about(&ToolArguments::Json(arguments));
    let command = json!({ "program": "cargo", "arguments": ["test", "--all"] });
    assert_eq!(said(command), "cargo test --all");
    let changes = json!([{ "path": "a.rs" }, { "path": "a.rs" }, { "path": "b.rs" }]);
    assert_eq!(said(json!({ "changes": changes })), "a.rs, b.rs");
    assert_eq!(said(json!({ "path": "a.rs", "lines": 3 })), "a.rs");
    assert_eq!(said(json!({ "paths": ["a.rs", "src"] })), "a.rs, src");
    assert_eq!(said(json!({ "levels": 2 })), r#"{"levels":2}"#);
}

#[test]
fn nothing_works_any_more_in_a_saved_chat() {
    let reply = Reply {
        parts: vec![ReplyPart::ToolCall(call("1"))],
        stop: StopReason::ToolCalls,
        usage: Usage::default(),
        keep: None,
    };
    let chat = Transcript::saved(&saved(vec![Entry::Reply(reply)]));
    assert_eq!(state(&chat, 0), ToolState::Failed);
}

#[test]
fn a_check_that_did_not_pass_is_told_in_words() {
    let names = ["code_not_worse", "another"].map(|name| CheckName(name.into()));
    let not_passed = names.into_iter().collect();
    let Some(Item::Problem(text)) = super::ended(&RunOutcome::Completed { not_passed }) else {
        panic!("it is a problem");
    };
    let worse = "some of the changed code got worse, or breaks a rule of the project";
    let other = "the check another did not pass";
    assert_eq!(text, format!("Finished, but {worse}; {other}."));
}

#[test]
fn a_text_is_found_in_what_was_said() {
    let items = [
        Item::User("Look at the Parser".into()),
        Item::Note("parser".into()),
        Item::Answer("It is fine".into()),
        Item::Answer("the parser is slow".into()),
    ];
    assert_eq!(said_with(&items, "parser"), [0, 3]);
    assert!(said_with(&items, "").is_empty());
}
