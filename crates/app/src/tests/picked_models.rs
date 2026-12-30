//! The model of each chat, what the providers offer, and how much of them is used.

use std::sync::Arc;

use crate::{
    chats::Conversation,
    models::{
        ChosenModel, Models as _, Offer, OfferedModels, PickedModel, Told, Usage, Usages, Who,
    },
    settings::Settings,
};

use super::{
    bench,
    conversation::{app, until},
    Bench, Turn,
};

impl Bench {
    /// How much of the subscriptions is used, as the window sees it.
    pub fn usages(&self) -> Usages {
        Usages::new(&self.accounts.offers, self.memory.clone())
    }
}

fn picked(name: &str) -> PickedModel {
    let model = ChosenModel {
        provider: "openrouter".into(),
        name: name.into(),
        label: name.into(),
        ..ChosenModel::default()
    };
    model.into()
}

#[tokio::test]
async fn a_chat_keeps_its_model_until_the_provider_has_it_no_more() {
    let bench = bench(vec![Turn::Say("done")]).await;
    let app = app(&bench);
    let chats = bench.project.chats().clone();
    let (mut chat, mut heard) = Conversation::new(bench.chat, chats.clone(), &app);
    chat.pick_model(picked("small")).unwrap();
    let usual = app.settings.now().model;
    assert_ne!(
        usual,
        Some(picked("small")),
        "the usual one stays as it was"
    );
    chat.say("hi".into()).unwrap();
    until(&mut chat, &mut heard, |chat| !chat.is_working()).await;

    let (mut again, _heard) = Conversation::new(bench.chat, chats.clone(), &app);
    assert_eq!(again.model(), usual);
    again.show(chats.load(bench.chat).await);
    assert_eq!(again.model(), Some(picked("small")));

    let nothing = Offer::Listed(Arc::new(OfferedModels::default()));
    app.state
        .change(|state| drop(state.offers.insert("openrouter".into(), nothing)));
    assert_eq!(again.model(), usual);
}

#[tokio::test]
async fn the_first_model_the_user_picks_is_also_the_usual_one() {
    let bench = bench(vec![]).await;
    let app = app(&bench);
    let edit = |settings: &mut Settings| settings.model = None;
    app.settings.change(Box::new(edit)).unwrap();
    let chats = bench.project.chats().clone();
    let (mut chat, _heard) = Conversation::new(bench.chat, chats, &app);
    chat.pick_model(PickedModel::Auto).unwrap();
    assert_eq!(app.settings.now().model, Some(PickedModel::Auto));
}

#[tokio::test]
async fn the_models_are_known_after_signing_in_and_gone_after_signing_out() {
    let bench = bench(vec![]).await;
    let (openrouter, state) = (bench.openrouter(), &bench.accounts.offers.state);
    let mut changes = state.changes();
    let listed = changes.wait_for(|state| state.offered("openrouter").is_some());
    let count = listed
        .await
        .unwrap()
        .offered("openrouter")
        .unwrap()
        .models
        .len();
    assert_eq!(count, 2);
    bench.accounts.sign_out(&openrouter).await.unwrap();
    assert!(state.now().offers.is_empty());
}

#[tokio::test]
async fn the_usage_the_user_looked_at_last_is_shown_again() {
    let bench = bench(vec![]).await;
    let usages = bench.usages();
    let names = usages.providers().into_iter().map(|one| one.name);
    assert_eq!(names.collect::<Vec<_>>(), ["codex", "copilot"]);
    assert_eq!(usages.looked_at(), None, "nobody is signed in there");
    for name in ["codex", "copilot"] {
        let who = Who::Somebody;
        usages
            .state
            .change(|state| drop(state.accounts.insert(name.into(), who)));
    }
    assert_eq!(usages.looked_at().unwrap().name, "codex");
    let copilot = bench.models.provider("copilot").unwrap();
    usages.look_at(&copilot).unwrap();
    assert_eq!(usages.looked_at().unwrap().name, "copilot");
}

#[tokio::test]
async fn what_a_provider_told_stays_when_it_cannot_be_asked() {
    let bench = bench(vec![]).await;
    let usages = bench.usages();
    let mut all = usages.providers().into_iter();
    let codex = all.next().unwrap();
    let before = Told {
        usage: Some(Usage::default()),
        ..Told::default()
    };
    let state = &usages.state;
    state.change(|state| drop(state.usages.insert("codex".into(), before)));
    // Nobody is signed in there.
    usages.ask(&codex);
    let mut changes = state.changes();
    let asked = changes.wait_for(|state| !state.usages["codex"].is_asked);
    let told = asked.await.unwrap().usages["codex"].clone();
    assert!(told.problem.is_some());
    assert_eq!(told.usage, Some(Usage::default()));
}
