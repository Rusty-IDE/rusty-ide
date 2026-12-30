//! A chat inside a file.

use crate::chats::{Conversation, Item, Spot};

use super::{
    bench,
    conversation::{app, until},
    Turn,
};

#[tokio::test]
async fn the_agent_knows_the_lines_and_the_user_sees_only_their_words() {
    let bench = bench(vec![Turn::Say("done")]).await;
    let app = app(&bench);
    let chats = bench.project.chats().clone();
    let (mut chat, mut heard) = Conversation::new(bench.chat, chats.clone(), &app);
    chat.spot = Some(Spot {
        file: "src/a.rs".into(),
        lines: 2..=3,
        text: "fn two()\n{}".into(),
    });
    // It is no command there.
    chat.say("/goal of this?".into()).unwrap();
    until(&mut chat, &mut heard, |chat| !chat.is_working()).await;

    let body = bench.provider.bodies.lock().unwrap()[0].clone();
    let told = body["messages"].to_string();
    assert!(told.contains("src/a.rs") && told.contains("lines 2 to 3"));
    assert!(told.contains("fn two()"));
    let tools = body["tools"].to_string();
    assert!(tools.contains("read_file") && !tools.contains("switch_skill"));

    let said = Item::User("/goal of this?".into());
    assert_eq!(chat.items()[0], said);
    let saved = chats.load(bench.chat).await.unwrap();
    assert_eq!(saved.transcript.items()[0], said);
    assert_eq!(chats.list().await.unwrap()[0].title, "/goal of this?");
}

#[tokio::test]
async fn the_agent_is_told_what_an_at_sign_means() {
    let bench = bench(vec![Turn::Say("done")]).await;
    let app = app(&bench);
    let (mut chat, mut heard) = Conversation::new(bench.chat, bench.project.chats().clone(), &app);
    chat.say("read @src/a.rs".into()).unwrap();
    until(&mut chat, &mut heard, |chat| !chat.is_working()).await;
    let body = bench.provider.bodies.lock().unwrap()[0].clone();
    let told = body["messages"].to_string();
    assert!(told.contains("read @src/a.rs") && told.contains("A path after an @"));
    assert_eq!(chat.items()[0], Item::User("read @src/a.rs".into()));
}
