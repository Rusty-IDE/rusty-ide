//! What the user hears about a chat while they look at another app.

use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

use async_trait::async_trait;
use rusty_core::models::WireFailure;
use serde_json::json;
use tokio::{
    sync::{mpsc::Receiver, oneshot},
    time::{sleep, timeout},
};

use crate::{
    chats::{Conversation, Heard},
    notifications::{Clicked, Notification, Notifier},
    settings::NotifyAbout,
    RustyApp,
};

use super::{
    bench,
    conversation::{app, until},
    Bench, Turn,
};

/// Keeps what it should show.
#[derive(Default)]
pub struct Board {
    shown: Mutex<Vec<(Notification, oneshot::Sender<()>)>>,
    put_away: Mutex<Vec<String>>,
}

#[async_trait]
impl Notifier for Board {
    async fn show(&self, notification: Notification) -> Result<Clicked, String> {
        let (click, clicked) = oneshot::channel();
        self.shown.lock().unwrap().push((notification, click));
        Ok(Box::pin(async move { clicked.await.is_ok() }))
    }

    async fn put_away(&self, id: &str) {
        self.put_away.lock().unwrap().push(id.into());
    }
}

impl Board {
    fn texts(&self) -> Vec<(String, &'static str)> {
        let shown = self.shown.lock().unwrap();
        let texts = shown.iter().map(|(one, _)| (one.title.clone(), one.text));
        texts.collect()
    }

    /// Waits until so many are there.
    async fn has(&self, count: usize) -> Vec<(String, &'static str)> {
        soon(|| self.texts().len() >= count).await;
        self.texts()
    }
}

async fn soon(is_so: impl Fn() -> bool) {
    let wait = async {
        while !is_so() {
            sleep(Duration::from_millis(5)).await;
        }
    };
    timeout(Duration::from_secs(20), wait).await.unwrap();
}

struct Desk {
    app: RustyApp,
    board: Arc<Board>,
    chat: Conversation,
    heard: Receiver<Heard>,
}

fn desk(bench: &Bench) -> Desk {
    let board = Arc::new(Board::default());
    let mut app = app(bench);
    app.notifications.notifier = board.clone();
    let chats = bench.project.chats().clone();
    let (chat, heard) = Conversation::new(bench.chat, chats, &app);
    Desk {
        app,
        board,
        chat,
        heard,
    }
}

impl Desk {
    async fn say(&mut self, text: &str) {
        self.chat.say(text.into()).unwrap();
        until(&mut self.chat, &mut self.heard, |chat| {
            !chat.is_working() || chat.asks().is_some()
        })
        .await;
    }

    fn user_comes_back(&self) {
        self.app.state.change(|state| state.is_in_front = true);
    }

    fn user_goes_away(&self) {
        self.app.state.change(|state| state.is_in_front = false);
    }

    fn wants(&self, about: NotifyAbout) {
        let edit = |settings: &mut crate::settings::Settings| settings.notifications = about;
        self.app.settings.change(Box::new(edit)).unwrap();
    }
}

const FINISHED: &str = "The agent finished.";
const PERMISSION: &str = "The agent needs your permission.";

fn touch() -> Turn {
    let command = json!({ "program": "touch", "arguments": ["new.txt"] });
    Turn::Call("run_command", command)
}

#[tokio::test]
async fn the_user_hears_what_a_chat_needs_but_no_details() {
    let failure = WireFailure::Status {
        status: 400,
        retry_after: None,
        body: "a secret".into(),
    };
    let bench = bench(vec![touch(), Turn::Say("done"), Turn::Fail(failure)]).await;
    let mut desk = desk(&bench);
    desk.say("Tidy up").await;
    let tells = |text| ("Tidy up".to_owned(), text);
    assert_eq!(desk.board.has(1).await, [tells(PERMISSION)]);
    desk.chat.pick(0);
    until(&mut desk.chat, &mut desk.heard, |chat| !chat.is_working()).await;
    assert_eq!(desk.board.has(2).await[1], tells(FINISHED));
    desk.say("more").await;
    let stopped = "The agent stopped before it was done.";
    assert_eq!(desk.board.has(3).await[2], tells(stopped));
}

#[tokio::test]
async fn a_click_goes_to_the_chat_and_coming_back_puts_the_rest_away() {
    let bench = bench(vec![Turn::Say("a"), Turn::Say("b")]).await;
    let mut desk = desk(&bench);
    desk.say("one").await;
    desk.board.has(1).await;
    // The click brings the user back before it is heard.
    desk.user_comes_back();
    soon(|| !desk.board.put_away.lock().unwrap().is_empty()).await;
    let (_, click) = desk.board.shown.lock().unwrap().remove(0);
    click.send(()).unwrap();
    soon(|| desk.app.state.now().show_chat == Some(bench.chat)).await;

    desk.app.state.change(|state| state.show_chat = None);
    desk.user_goes_away();
    desk.say("two").await;
    desk.board.has(1).await;
    desk.user_comes_back();
    soon(|| desk.board.put_away.lock().unwrap().len() == 2).await;
    let id = bench.chat.0.to_string();
    assert_eq!(*desk.board.put_away.lock().unwrap(), [id.clone(), id]);
    assert_eq!(desk.app.state.now().show_chat, None);
}

#[tokio::test]
async fn the_user_hears_nothing_they_see_or_do_not_want() {
    let turns = ["a", "b", "c", "d"].map(Turn::Say);
    let bench = bench(turns.into()).await;
    let mut desk = desk(&bench);
    desk.user_comes_back();
    desk.say("in front").await;
    desk.user_goes_away();
    let without_runs = NotifyAbout {
        runs: false,
        ..NotifyAbout::default()
    };
    desk.wants(without_runs);
    desk.say("not wanted").await;
    let always = NotifyAbout {
        only_in_background: false,
        ..NotifyAbout::default()
    };
    desk.user_comes_back();
    desk.wants(always);
    desk.say("wanted").await;
    assert_eq!(desk.board.has(1).await.len(), 1);
    sleep(Duration::from_millis(50)).await;
    assert_eq!(desk.board.texts().len(), 1);
}

#[tokio::test]
async fn stopping_the_agent_is_no_news_for_the_user() {
    let bench = bench(vec![touch()]).await;
    let mut desk = desk(&bench);
    desk.say("go").await;
    desk.board.has(1).await;
    desk.chat.stop();
    until(&mut desk.chat, &mut desk.heard, |chat| !chat.is_working()).await;
    sleep(Duration::from_millis(50)).await;
    assert_eq!(desk.board.texts().len(), 1);
}
