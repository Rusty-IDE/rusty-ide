//! Pausing and stopping a run, and how hard the model thinks.

use std::{sync::Arc, time::Duration};

use rusty_core::protocol::RunOutcome;
use serde_json::json;
use tokio::{
    sync::{mpsc::Receiver, Notify},
    time::sleep,
};

use crate::{
    chats::{Change, Conversation, Heard, Item, Pace, Steer},
    models::{ChosenModel, Effort, OfferedModel, PickedModel},
};

use super::{
    bench,
    conversation::{app, until},
    Bench, Turn,
};

fn opened(bench: &Bench) -> (Conversation, Receiver<Heard>) {
    let chats = bench.project.chats().clone();
    Conversation::new(bench.chat, chats, &app(bench))
}

impl Bench {
    /// Waits until the model was asked this often.
    async fn is_asked(&self, times: usize) {
        while self.provider.bodies.lock().unwrap().len() < times {
            sleep(Duration::from_millis(5)).await;
        }
    }
}

#[tokio::test]
async fn a_paused_run_ends_its_step_and_holds() {
    let go_on = Arc::new(Notify::new());
    let turns = vec![Turn::WaitFor(go_on.clone(), "first"), Turn::Say("both")];
    let bench = bench(turns).await;
    let (mut chat, mut heard) = opened(&bench);
    chat.say("one".into()).unwrap();
    // The run is not there yet, so it hears of this later.
    chat.pause();
    assert_eq!(chat.pace(), Pace::Pausing);
    // The run is there when the list of chats has it.
    while !chat
        .hear(heard.recv().await.unwrap())
        .contains(&Change::ChatList)
    {}
    tokio::spawn(async move {
        // The model still answers when the run hears of it.
        sleep(Duration::from_millis(500)).await;
        go_on.notify_one();
    });
    until(&mut chat, &mut heard, |chat| chat.pace() == Pace::Paused).await;
    assert!(chat.is_working());
    // The Git panel asks before a pull then.
    assert!(bench
        .accounts
        .offers
        .state
        .now()
        .working
        .contains(&bench.chat));

    chat.say("two".into()).unwrap();
    assert_eq!(chat.pace(), Pace::Paused, "a message does not end it");
    sleep(Duration::from_millis(200)).await;
    assert_eq!(bench.provider.bodies.lock().unwrap().len(), 1);
    chat.go_on();
    until(&mut chat, &mut heard, |chat| !chat.is_working()).await;
    assert_eq!(chat.items().last(), Some(&Item::Answer("both".into())));
}

#[tokio::test]
async fn a_paused_run_can_be_stopped() {
    let never = Arc::new(Notify::new());
    let mut bench = bench(vec![Turn::WaitFor(never, "x")]).await;
    let chats = bench.project.chats().clone();
    bench.say("go");
    bench.is_asked(1).await;
    chats.steer(bench.chat, Steer::Pause);
    chats.steer(bench.chat, Steer::Stop);
    assert_eq!(bench.ends().await.0, RunOutcome::Cancelled);
}

#[tokio::test]
async fn a_run_that_only_starts_can_be_stopped() {
    let never = Arc::new(Notify::new());
    let bench = bench(vec![Turn::WaitFor(never, "x")]).await;
    let (mut chat, mut heard) = opened(&bench);
    chat.say("go".into()).unwrap();
    chat.stop();
    // This does not take the place of stopping.
    chat.pause();
    until(&mut chat, &mut heard, |chat| !chat.is_working()).await;
    assert_eq!(chat.items().last(), Some(&Item::Note("Stopped.".into())));
}

#[tokio::test]
async fn the_model_thinks_as_hard_as_the_user_wants() {
    let bench = bench(vec![Turn::Say("a"), Turn::Say("b")]).await;
    let app = app(&bench);
    let chats = bench.project.chats().clone();
    let (mut chat, mut heard) = Conversation::new(bench.chat, chats, &app);
    for effort in [None, Some(Effort::High)] {
        let Some(PickedModel::One(model)) = chat.model() else {
            panic!("the user picked one");
        };
        let model = ChosenModel { effort, ..model };
        chat.pick_model(model.into()).unwrap();
        chat.say("hi".into()).unwrap();
        until(&mut chat, &mut heard, |chat| !chat.is_working()).await;
    }
    let bodies = bench.provider.bodies.lock().unwrap();
    assert!(bodies[0].get("reasoning").is_none(), "{}", bodies[0]);
    assert_eq!(bodies[1]["reasoning"], json!({ "effort": "high" }));
}

#[tokio::test]
async fn another_model_thinks_as_hard_when_it_can() {
    let bench = bench(vec![]).await;
    let provider = bench.openrouter();
    let model = |efforts: &[Effort]| OfferedModel {
        name: "m".into(),
        label: "M".into(),
        efforts: efforts.into(),
    };
    let before = ChosenModel {
        effort: Some(Effort::Max),
        ..ChosenModel::default()
    };
    let picked = |efforts| ChosenModel::new(&provider, &model(efforts), Some(&before)).effort;
    assert_eq!(picked(&[Effort::Low, Effort::Max]), Some(Effort::Max));
    assert_eq!(picked(&[Effort::Low]), None);
}
