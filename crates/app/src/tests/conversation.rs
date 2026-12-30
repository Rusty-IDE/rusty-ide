use std::{sync::Arc, time::Duration};

use serde_json::json;
use tokio::sync::mpsc::Receiver;

use crate::{
    chats::{Change, ChatId, Conversation, Heard, Item},
    models::ChosenModel,
    notifications::Notifications,
    platform::Platform as _,
    processes::Processes,
    saved::{JsonFile, Saved},
    settings::Settings,
    state::SharedState,
    terminals::Terminals,
    updates::Updates,
    web_search::SearchKeys,
    RustyApp, Threads,
};

use super::{bench, drawer::ReplacesNothing, Bench, Turn};

fn no_updates(settings: &Arc<JsonFile<Settings>>, processes: &Processes) -> Updates {
    Updates {
        source: None,
        installer: Arc::new(ReplacesNothing),
        settings: settings.clone(),
        state: SharedState::default(),
        processes: processes.clone(),
        threads: Threads::current(),
        file: "nowhere".into(),
    }
}

pub fn app(bench: &Bench) -> RustyApp {
    let settings = JsonFile::<Settings>::open(bench.folder.path().join("settings.json")).0;
    let model = ChosenModel {
        provider: "openrouter".into(),
        name: "large".into(),
        label: "Large".into(),
        ..ChosenModel::default()
    };
    let edit = |settings: &mut Settings| settings.model = Some(model.into());
    settings.change(Box::new(edit)).unwrap();
    let settings = Arc::new(settings);
    let state = bench.accounts.offers.state.clone();
    let processes = Processes::new(Threads::current());
    RustyApp {
        updates: no_updates(&settings, &processes),
        notifications: Notifications {
            notifier: bench.drawer.notifier(),
            settings: settings.clone(),
            state: state.clone(),
            threads: Threads::current(),
        },
        documents: bench.documents.clone(),
        terminals: Terminals::new(Arc::new(bench.drawer.clone())),
        settings,
        memory: bench.memory.clone(),
        state,
        usages: bench.usages(),
        search_keys: SearchKeys::of(&bench.models),
        models: bench.models.clone(),
        accounts: bench.accounts.clone(),
        projects: bench.projects.clone(),
        processes,
        startup: vec![],
        problems: vec![],
    }
}

/// Listens until this is so, and returns what changed.
pub async fn until(
    chat: &mut Conversation,
    heard: &mut Receiver<Heard>,
    is_so: impl Fn(&Conversation) -> bool,
) -> Vec<Change> {
    let mut changes = Vec::new();
    while !is_so(chat) {
        let news = tokio::time::timeout(Duration::from_secs(20), heard.recv());
        changes.extend(chat.hear(news.await.unwrap().unwrap()));
    }
    changes
}

#[tokio::test]
async fn the_user_answers_what_is_asked_and_sees_what_came_of_it() {
    let command = json!({ "program": "touch", "arguments": ["new.txt"] });
    let turns = vec![Turn::Call("run_command", command), Turn::Say("done")];
    let bench = bench(turns).await;
    let chats = bench.project.chats().clone();
    let (mut chat, mut heard) = Conversation::new(ChatId::new(), chats, &app(&bench));
    chat.say("make a file".into()).unwrap();
    assert!(chat.is_working());

    until(&mut chat, &mut heard, |chat| chat.asks().is_some()).await;
    let choices = chat.asks().unwrap().choices.iter();
    let labels: Vec<_> = choices.map(|one| one.label.as_str()).collect();
    assert_eq!((labels[0], labels[labels.len() - 1]), ("Allow", "Refuse"));
    assert_eq!(chat.pick(9), []);
    chat.pick(0);
    assert!(chat.asks().is_none());

    let changes = until(&mut chat, &mut heard, |chat| !chat.is_working()).await;
    assert!(changes.contains(&Change::ChatList));
    assert!(bench.folder.path().join("new.txt").is_file());
    assert_eq!(chat.items()[0], Item::User("make a file".into()));
    assert_eq!(chat.items().last(), Some(&Item::Answer("done".into())));
}

#[tokio::test]
async fn nothing_is_sent_without_a_model() {
    let bench = bench(vec![]).await;
    let app = app(&bench);
    let edit = |settings: &mut Settings| settings.model = None;
    app.settings.change(Box::new(edit)).unwrap();
    let chats = bench.project.chats().clone();
    let (mut chat, _heard) = Conversation::new(ChatId::new(), chats, &app);
    assert_eq!(chat.say("hi".into()), Err("Pick a model first.".into()));
    assert!(!chat.is_working());
    assert!(chat.items().is_empty());
}
