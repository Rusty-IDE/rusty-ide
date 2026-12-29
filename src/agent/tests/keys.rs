use rusty_core::protocol::Secret;

use super::{
    super::{Provider, SignIn, PROVIDERS},
    bench,
    provider::openrouter,
    Turn,
};

#[tokio::test]
async fn the_key_signs_requests_and_is_saved_nowhere_else() {
    let mut bench = bench(vec![Turn::Say("hello")]).await;
    bench.say("hi");
    bench.ends().await;
    assert_eq!(*bench.provider.signed.lock().unwrap(), ["Bearer a-key"]);
    let mut chats = Vec::new();
    for file in ["chats.db", "chats.db-wal"] {
        let file = bench.folder.path().join(".rusty/chats").join(file);
        chats.extend(std::fs::read(file).unwrap_or_default());
    }
    let holds = |text: &[u8]| chats.windows(text.len()).any(|part| part == text);
    assert!(holds(b"hello"), "the chat is saved");
    assert!(!holds(b"a-key"));
}

#[tokio::test]
async fn a_new_key_replaces_the_old_one() {
    let bench = bench(vec![]).await;
    let saved = bench
        .project
        .save_key(openrouter(), Secret::new("new".into()));
    saved.await.unwrap();
    let drawer = bench.drawer.0.lock().unwrap();
    assert_eq!(drawer.values().collect::<Vec<_>>(), ["new"]);
}

#[tokio::test]
async fn models_are_listed_only_after_signing_in() {
    let bench = bench(vec![]).await;
    let list = bench.project.models(openrouter()).await.unwrap();
    assert_eq!(list.models.len(), 2);
    let mistral = Provider::named("mistral").unwrap();
    let why = bench.project.models(mistral).await.unwrap_err();
    assert_eq!(why, "Enter an API key to see the models.");
    let codex = Provider::named("codex").unwrap();
    let why = bench.project.models(codex).await.unwrap_err();
    assert!(why.contains("codex login"), "{why}");
}

/// A wrong name would only be noticed by a user of that provider.
#[tokio::test]
async fn the_core_knows_every_provider() {
    let bench = bench(vec![]).await;
    for provider in PROVIDERS.iter().filter(|one| one.sign_in == SignIn::Key) {
        let saved = bench.project.save_key(provider, Secret::new("key".into()));
        saved.await.unwrap();
        let list = bench.project.models(provider).await;
        assert!(list.is_ok(), "{}: {list:?}", provider.label);
    }
}
