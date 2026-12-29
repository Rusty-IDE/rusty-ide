use std::time::Duration;

use crate::{
    models::{Models as _, Provider, Step, Way, Who},
    processes::State,
    state::AppState,
};

use super::{bench, Bench, Turn};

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
    let saved = bench.accounts.save_key(bench.openrouter(), "new".into());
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
    for provider in providers {
        if !matches!(bench.accounts.of(provider).way(), Way::Key(_)) {
            continue;
        }
        let saved = bench.accounts.save_key(provider, "key".into());
        saved.await.unwrap();
        let list = bench.models.list(provider).await;
        assert!(list.is_ok(), "{}: {list:?}", provider.label);
    }
}

impl Bench {
    fn copilot(&self) -> &'static Provider {
        self.models.provider("copilot").unwrap()
    }

    async fn until(&self, what: impl Fn(&AppState) -> bool) -> AppState {
        let mut changes = self.accounts.state.changes();
        let now = tokio::time::timeout(Duration::from_secs(60), changes.wait_for(|now| what(now)));
        let now = now.await.expect("it comes soon").unwrap();
        now.clone()
    }

    async fn until_code(&self) -> Step {
        let state = self.until(|state| state.sign_ins.contains_key("copilot"));
        state.await.sign_ins["copilot"].clone()
    }
}

#[tokio::test(start_paused = true)]
async fn the_user_enters_a_code_in_the_browser_and_is_signed_in() {
    let bench = bench(vec![]).await;
    assert_eq!(bench.accounts.check(bench.copilot()).await, Ok(Who::Nobody));
    bench.accounts.sign_in(bench.copilot());
    let step = bench.until_code().await;
    assert_eq!(step.page, "https://github.com/login/device");
    assert_eq!(step.code, "AB-12");

    bench.provider.entered.notify_one();
    let octocat = Who::Named("octocat".into());
    let state = bench.until(|state| state.accounts["copilot"] == octocat);
    state.await;
    bench.until(|state| state.sign_ins.is_empty()).await;
    assert_eq!(bench.accounts.check(bench.copilot()).await, Ok(octocat));

    bench.accounts.sign_out(bench.copilot()).await.unwrap();
    assert_eq!(bench.accounts.check(bench.copilot()).await, Ok(Who::Nobody));
    let drawer = bench.drawer.0.lock().unwrap();
    assert!(!drawer.keys().any(|name| name.contains("copilot")));
}

#[tokio::test(start_paused = true)]
async fn a_sign_in_can_be_stopped_and_started_again() {
    let bench = bench(vec![]).await;
    bench.accounts.sign_in(bench.copilot());
    bench.until_code().await;
    bench.accounts.cancel(bench.copilot());
    bench.until(|state| state.sign_ins.is_empty()).await;
    let shown = bench.accounts.processes.shown().borrow().clone();
    let sign_in = shown.iter().find(|one| one.name == "GitHub Copilot");
    assert_eq!(sign_in.unwrap().state, State::Stopped);

    bench.accounts.sign_in(bench.copilot());
    bench.until_code().await;
}

#[tokio::test]
async fn signing_out_of_codex_removes_its_file() {
    let bench = bench(vec![]).await;
    let codex = bench.models.provider("codex").unwrap();
    assert_eq!(bench.accounts.check(codex).await, Ok(Who::Nobody));
    let file = bench.folder.path().join("codex/auth.json");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, "{}").unwrap();
    assert_eq!(bench.accounts.check(codex).await, Ok(Who::Somebody));
    assert!(bench.accounts.of(codex).sign_out_also().is_some());
    bench.accounts.sign_out(codex).await.unwrap();
    assert!(!file.exists());
}
