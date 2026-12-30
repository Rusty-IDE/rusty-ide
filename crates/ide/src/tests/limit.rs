//! How full a chat is, and a chat that waits until the limit of the provider starts again.

use gpui_kit::{AnyWindowHandle, TestAppContext};
use jiff::{SignedDuration, Timestamp};
use rusty_app::{
    chats::{ChatId, Fill, SavedChat, Wait},
    saved::Saved as _,
};

use super::{
    choose_a_model, click, is_there,
    made_up::{bench, open, Bench},
};

/// The app with a chat that waits for a limit, which starts again after so many hours.
fn waits(hours: i64) -> Bench {
    let bench = bench();
    choose_a_model(&bench.settings);
    let chat = ChatId::new();
    *bench.said.6.chat.lock().unwrap() = Some(SavedChat {
        id: chat,
        title: "Tidy up".into(),
        used: "12:00".into(),
        messages: 1,
    });
    *bench.said.6.fill.lock().unwrap() = Some(Fill {
        used: 75_000,
        window: 100_000,
    });
    let until = Timestamp::now() + SignedDuration::from_hours(hours);
    let wait = Wait { chat, until };
    let edit = bench
        .memory
        .change(Box::new(|memory| memory.waits = vec![wait]));
    edit.unwrap();
    bench
}

fn sees(ids: [&'static str; 3], window: AnyWindowHandle, cx: &mut TestAppContext) -> [bool; 3] {
    ids.map(|id| is_there(id, window, cx))
}

const PARTS: [&str; 3] = ["fill", "cancel-wait", "continue-now"];

#[gpui_kit::test]
fn a_waiting_chat_is_opened_with_the_app(cx: &mut TestAppContext) {
    let bench = waits(2);
    let window = open(bench.app, cx);
    assert_eq!(sees(PARTS, window, cx), [true, true, false]);
    click("cancel-wait", window, cx);
    assert_eq!(sees(PARTS, window, cx), [true, false, false]);
    assert_eq!(bench.memory.now().waits, []);
}

#[gpui_kit::test]
fn the_user_is_asked_when_the_time_passed_before(cx: &mut TestAppContext) {
    let bench = waits(-2);
    let window = open(bench.app, cx);
    assert_eq!(sees(PARTS, window, cx), [true, true, true]);
    assert!(bench.said.0.lock().unwrap().is_empty(), "it asks first");
    click("continue-now", window, cx);
    let said = bench.said.0.lock().unwrap().clone();
    assert_eq!(said, ["Continue. to Large"]);
    assert_eq!(sees(PARTS, window, cx), [true, false, false]);
    assert_eq!(bench.memory.now().waits, []);
}
