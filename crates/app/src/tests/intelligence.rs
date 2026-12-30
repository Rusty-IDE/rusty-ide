//! Auto, the tool that decides, and the keys for searching the web.

use serde_json::Value;

use crate::{
    chats::{Conversation, Item},
    intelligence::{Intelligence, Levels},
    models::{ChosenModel, PickedModel},
    saved::Saved as _,
    settings::Settings,
    web_search::{SearchKeys, SERVICES},
};

use super::{
    bench,
    conversation::{app, until},
    Bench, Turn,
};

fn model(name: &str) -> ChosenModel {
    ChosenModel {
        provider: "openrouter".into(),
        name: name.into(),
        label: name.into(),
        ..ChosenModel::default()
    }
}

fn levels() -> Levels {
    Levels {
        light: Some(model("small")),
        standard: Some(model("small")),
        heavy: Some(model("large")),
    }
}

/// The tools the model was told about.
fn tools(body: &Value) -> Vec<&str> {
    let tools = body["tools"].as_array().unwrap().iter();
    tools
        .filter_map(|tool| tool["function"]["name"].as_str())
        .collect()
}

#[tokio::test]
async fn auto_picks_the_model_and_says_so() {
    let bench = bench(vec![Turn::Say("done")]).await;
    let app = app(&bench);
    let edit = |settings: &mut Settings| {
        settings.model = Some(PickedModel::Auto);
        settings.intelligence.levels = levels();
    };
    app.settings.change(Box::new(edit)).unwrap();
    let chats = bench.project.chats().clone();
    let (mut chat, mut heard) = Conversation::new(bench.chat, chats, &app);
    chat.say("build it all".into()).unwrap();
    until(&mut chat, &mut heard, |chat| !chat.is_working()).await;
    assert_eq!(bench.provider.bodies.lock().unwrap()[0]["model"], "large");
    let notes = chat.items().iter().filter_map(|item| match item {
        Item::Note(note) => Some(note.as_str()),
        _ => None,
    });
    let notes: Vec<_> = notes.collect();
    assert_eq!(notes, ["Auto picked large: heavy work, 90% sure."]);
}

#[tokio::test]
async fn auto_needs_a_model_for_each_level() {
    let bench = bench(vec![]).await;
    let app = app(&bench);
    let edit = |settings: &mut Settings| {
        settings.model = Some(PickedModel::Auto);
        settings.intelligence.levels = Levels {
            heavy: None,
            ..levels()
        };
    };
    app.settings.change(Box::new(edit)).unwrap();
    let chats = bench.project.chats().clone();
    let (mut chat, _heard) = Conversation::new(bench.chat, chats, &app);
    let why = chat.say("hi".into()).unwrap_err();
    assert!(why.contains("heavy work"), "{why}");
    let why = app.settings.now().intelligence;
    assert!(why.why_no_auto(&app.state.now()).is_some());
    let ready = Intelligence {
        levels: levels(),
        ..Intelligence::default()
    };
    assert_eq!(ready.why_no_auto(&app.state.now()), None);
}

impl Bench {
    /// What the model was told with the last message.
    fn last_body(&self) -> Value {
        self.provider.bodies.lock().unwrap().last().unwrap().clone()
    }
}

#[tokio::test]
async fn the_agent_can_ask_for_a_decision_only_when_the_user_wants_it() {
    let mut bench = bench(vec![Turn::Say("a"), Turn::Say("b")]).await;
    bench.say("one");
    bench.ends().await;
    assert!(!tools(&bench.last_body()).contains(&"decide"));
    let edit = |settings: &mut Settings| settings.intelligence.decides = true;
    bench.settings.change(Box::new(edit)).unwrap();
    bench.say("two");
    bench.ends().await;
    assert!(tools(&bench.last_body()).contains(&"decide"));
}

#[tokio::test]
async fn the_key_of_a_search_service_is_saved_and_forgotten() {
    let bench = bench(vec![]).await;
    let keys = SearchKeys::of(&bench.models);
    let [tavily, exa] = SERVICES;
    keys.save(tavily, "mine".into()).await.unwrap();
    assert_eq!(keys.is_there(tavily).await, Ok(true));
    assert_eq!(keys.is_there(exa).await, Ok(false));
    keys.forget(tavily).await.unwrap();
    assert_eq!(keys.is_there(tavily).await, Ok(false));
}
