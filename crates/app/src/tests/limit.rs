//! What a chat does when the limit of the provider is reached, and how full it is.

use std::time::Duration;

use jiff::{SignedDuration, Timestamp};
use rusty_core::models::WireFailure;
use tokio::{sync::mpsc::Receiver, time::sleep};

use crate::chats::{waiting, Conversation, Heard, Item, Stage, Wait};

use super::{
    bench,
    conversation::{app, until},
    Bench, Turn,
};

fn used_up(until: Timestamp) -> Turn {
    let until = until.as_second();
    let body = format!(r#"{{"error":{{"type":"usage_limit_reached","resets_at":{until}}}}}"#);
    Turn::Fail(WireFailure::Status {
        status: 429,
        retry_after: None,
        body,
    })
}

fn ago(seconds: i64) -> Timestamp {
    Timestamp::now() - SignedDuration::from_secs(seconds)
}

fn opened(bench: &Bench) -> (Conversation, Receiver<Heard>) {
    Conversation::new(bench.chat, bench.project.chats().clone(), &app(bench))
}

/// A chat whose run ended at a limit.
async fn stopped(bench: &Bench) -> (Conversation, Receiver<Heard>) {
    let (mut chat, mut heard) = opened(bench);
    chat.say("hi".into()).unwrap();
    until(&mut chat, &mut heard, |chat| !chat.is_working()).await;
    (chat, heard)
}

/// The same chat after the app was started again.
async fn opened_again(bench: &Bench) -> (Conversation, Receiver<Heard>) {
    let (mut chat, heard) = opened(bench);
    chat.show(bench.project.chats().load(bench.chat).await);
    (chat, heard)
}

#[tokio::test]
async fn a_chat_goes_on_by_itself_when_the_limit_starts_again() {
    // A minute later it goes on, which is soon.
    let bench = bench(vec![used_up(ago(58)), Turn::Say("done")]).await;
    let (mut chat, mut heard) = stopped(&bench).await;
    let Some(Item::Problem(why)) = chat.items().last() else {
        panic!("the user hears of it");
    };
    assert!(why.contains("It starts again at "), "{why}");
    assert_eq!(chat.limit().unwrap().stage, Stage::Reached);
    sleep(Duration::from_millis(50)).await;
    assert!(!chat.is_working(), "the user did not want it yet");

    chat.wait_for_limit().unwrap();
    assert_eq!(chat.limit().unwrap().stage, Stage::Waits);
    assert_eq!(bench.memory.now().waits.len(), 1);
    let is_done = |chat: &Conversation| chat.items().last() == Some(&Item::Answer("done".into()));
    until(&mut chat, &mut heard, |chat| {
        is_done(chat) && !chat.is_working()
    })
    .await;
    assert!(chat.items().contains(&Item::User("Continue.".into())));
    assert_eq!(chat.limit(), None);
    assert_eq!(bench.memory.now().waits, []);
}

#[tokio::test]
async fn a_message_or_a_change_of_mind_ends_the_wait() {
    let later = ago(-3600);
    let turns = vec![used_up(later), Turn::Say("a"), used_up(later)];
    let bench = bench(turns).await;
    let (mut chat, mut heard) = stopped(&bench).await;
    chat.wait_for_limit().unwrap();
    chat.say("go on now".into()).unwrap();
    assert_eq!((chat.limit(), bench.memory.now().waits), (None, vec![]));
    until(&mut chat, &mut heard, |chat| !chat.is_working()).await;
    assert_eq!(chat.limit(), None);

    chat.say("more".into()).unwrap();
    until(&mut chat, &mut heard, |chat| !chat.is_working()).await;
    chat.wait_for_limit().unwrap();
    chat.forget_limit().unwrap();
    assert_eq!((chat.limit(), bench.memory.now().waits), (None, vec![]));
}

#[tokio::test]
async fn a_wait_survives_the_end_of_the_app() {
    let turns = vec![used_up(ago(-3600)), Turn::Say("done")];
    let bench = bench(turns).await;
    let (mut chat, _heard) = stopped(&bench).await;
    chat.wait_for_limit().unwrap();
    let chats = bench.project.chats().clone();
    let waits = waiting(chats.as_ref(), &bench.memory.now()).await;
    assert_eq!(waits, [bench.chat]);
    let (again, _) = opened_again(&bench).await;
    assert_eq!(again.limit().unwrap().stage, Stage::Waits);

    // The time passed while nobody was there. So the user is asked.
    let wait = Wait {
        chat: bench.chat,
        until: ago(3600),
    };
    let passed = bench
        .memory
        .change(Box::new(|memory| memory.waits = vec![wait]));
    passed.unwrap();
    let (mut again, mut heard) = opened_again(&bench).await;
    assert_eq!(again.limit().unwrap().stage, Stage::Over);
    again.go_on_after_limit().unwrap();
    assert_eq!(bench.memory.now().waits, []);
    until(&mut again, &mut heard, |chat| !chat.is_working()).await;
    assert_eq!(again.items().last(), Some(&Item::Answer("done".into())));
}

#[tokio::test]
async fn a_chat_says_how_full_it_is_also_when_it_is_opened_again() {
    let bench = bench(vec![Turn::Say("done")]).await;
    let (chat, _) = opened(&bench);
    assert_eq!(chat.fill(), None);
    let (chat, _heard) = stopped(&bench).await;
    let fill = chat.fill().unwrap();
    assert_eq!(fill.window, 100_000);
    assert!(fill.used > 1_000 && fill.percent() < 50, "{fill:?}");
    assert_eq!(fill.left(), fill.window - fill.used);
    assert_eq!(opened_again(&bench).await.0.fill(), Some(fill));
}
