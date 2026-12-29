use crate::models::{Models as _, SignIn};

use super::{bench, Turn};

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
    let saved = bench.models.save_key(bench.openrouter(), "new".into());
    saved.await.unwrap();
    let drawer = bench.drawer.0.lock().unwrap();
    assert_eq!(drawer.values().collect::<Vec<_>>(), ["new"]);
}

#[tokio::test]
async fn models_are_listed_only_after_signing_in() {
    let bench = bench(vec![]).await;
    let list = bench.models.list(bench.openrouter()).await.unwrap();
    assert_eq!(list.models.len(), 2);
    let mistral = bench.models.provider("mistral").unwrap();
    let why = bench.models.list(mistral).await.unwrap_err();
    assert_eq!(why, "Enter an API key to see the models.");
    let codex = bench.models.provider("codex").unwrap();
    let why = bench.models.list(codex).await.unwrap_err();
    assert!(why.contains("codex login"), "{why}");
}

/// A wrong name would only be noticed by a user of that provider.
#[tokio::test]
async fn the_core_knows_every_provider() {
    let bench = bench(vec![]).await;
    let providers = bench.models.providers().iter();
    for provider in providers.filter(|one| one.sign_in == SignIn::Key) {
        let saved = bench.models.save_key(provider, "key".into());
        saved.await.unwrap();
        let list = bench.models.list(provider).await;
        assert!(list.is_ok(), "{}: {list:?}", provider.label);
    }
}
