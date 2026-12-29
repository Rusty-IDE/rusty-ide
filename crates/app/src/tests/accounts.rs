use std::time::Duration;

use rusty_core::protocol::{Credentials as _, Secret};

use crate::{
    models::{Models as _, OwnServer, Provider, Step, Way, Who},
    processes::{Shown, State},
    saved::Saved as _,
    settings::{ChosenModel, Settings},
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
    let openrouter = bench.openrouter();
    let saved = bench.accounts.save_key(&openrouter, "new".into());
    saved.await.unwrap();
    let drawer = bench.drawer.0.lock().unwrap();
    assert_eq!(drawer.values().collect::<Vec<_>>(), ["new"]);
}

#[tokio::test]
async fn models_are_listed_only_after_signing_in() {
    let bench = bench(vec![]).await;
    let list = bench.models.list(&bench.openrouter()).await.unwrap();
    assert_eq!(list.models.len(), 2);
    let mistral = bench.models.provider("mistral").unwrap();
    let why = bench.models.list(&mistral).await.unwrap_err();
    assert_eq!(why, "Enter an API key to see the models.");
    let codex = bench.models.provider("codex").unwrap();
    let why = bench.models.list(&codex).await.unwrap_err();
    assert_eq!(why, "Sign in to see the models.");
}

/// A wrong name would only be noticed by a user of that provider.
#[tokio::test]
async fn the_core_knows_every_provider() {
    let bench = bench(vec![]).await;
    let providers = bench.models.providers();
    for provider in &providers {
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
    fn copilot(&self) -> Provider {
        self.models.provider("copilot").unwrap()
    }

    async fn until(&self, what: impl Fn(&AppState) -> bool) -> AppState {
        let mut changes = self.accounts.state.changes();
        let now = tokio::time::timeout(Duration::from_secs(60), changes.wait_for(|now| what(now)));
        let now = now.await.expect("it comes soon").unwrap();
        now.clone()
    }

    async fn until_code(&self) -> Step {
        self.until_page("copilot").await
    }

    async fn until_page(&self, provider: &str) -> Step {
        let state = self.until(|state| state.sign_ins.contains_key(provider));
        state.await.sign_ins[provider].clone()
    }

    /// Waits until the sign-in of Codex ended.
    async fn codex_ends(&self) -> State {
        let sign_in = |all: &Vec<Shown>| {
            let sign_in = all.iter().find(|one| one.name == "Codex");
            sign_in.unwrap().state.clone()
        };
        let mut shown = self.accounts.processes.shown();
        let ended = shown.wait_for(|all| sign_in(all) != State::Working);
        let ended = tokio::time::timeout(Duration::from_secs(10), ended).await;
        let ended = ended.expect("it ends").unwrap().clone();
        sign_in(&ended)
    }
}

#[tokio::test(start_paused = true)]
async fn the_user_enters_a_code_in_the_browser_and_is_signed_in() {
    let bench = bench(vec![]).await;
    assert_eq!(
        bench.accounts.check(&bench.copilot()).await,
        Ok(Who::Nobody)
    );
    bench.accounts.sign_in(&bench.copilot());
    let step = bench.until_code().await;
    assert_eq!(step.page, "https://github.com/login/device");
    assert_eq!(step.code.as_deref(), Some("AB-12"));

    bench.provider.entered.notify_one();
    let octocat = Who::Named("octocat".into());
    let state = bench.until(|state| state.accounts["copilot"] == octocat);
    state.await;
    bench.until(|state| state.sign_ins.is_empty()).await;
    assert_eq!(bench.accounts.check(&bench.copilot()).await, Ok(octocat));

    bench.accounts.sign_out(&bench.copilot()).await.unwrap();
    assert_eq!(
        bench.accounts.check(&bench.copilot()).await,
        Ok(Who::Nobody)
    );
    let drawer = bench.drawer.0.lock().unwrap();
    assert!(!drawer.keys().any(|name| name.contains("copilot")));
}

#[tokio::test(start_paused = true)]
async fn a_sign_in_can_be_stopped_and_started_again() {
    let bench = bench(vec![]).await;
    bench.accounts.sign_in(&bench.copilot());
    bench.until_code().await;
    bench.accounts.cancel(&bench.copilot());
    bench.until(|state| state.sign_ins.is_empty()).await;
    let shown = bench.accounts.processes.shown().borrow().clone();
    let sign_in = shown.iter().find(|one| one.name == "GitHub Copilot");
    assert_eq!(sign_in.unwrap().state, State::Stopped);

    bench.accounts.sign_in(&bench.copilot());
    bench.until_code().await;
}

#[tokio::test]
async fn signing_out_of_codex_removes_its_file() {
    let bench = bench(vec![]).await;
    let codex = bench.models.provider("codex").unwrap();
    assert_eq!(bench.accounts.check(&codex).await, Ok(Who::Nobody));
    let file = bench.folder.path().join("codex/auth.json");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, "{}").unwrap();
    assert_eq!(bench.accounts.check(&codex).await, Ok(Who::Somebody));
    bench.accounts.sign_out(&codex).await.unwrap();
    assert!(!file.exists());
    let (name, renewed) = (codex.credential(), Secret::new("new".into()));
    let late = bench.models.keys.replace(&name, renewed).await;
    late.unwrap_err();
    assert!(!file.exists(), "the user stays signed out");
}

#[tokio::test]
async fn codex_signs_in_with_its_program_after_the_user_agreed_to_download_it() {
    let bench = bench(vec![]).await;
    let codex = bench.models.provider("codex").unwrap();
    bench.accounts.sign_in(&codex);
    let State::Failed(why) = bench.codex_ends().await else {
        panic!("nobody agreed yet")
    };
    assert!(why.contains("program is not there"), "{why}");

    let home = bench.folder.path().join("codex");
    let mut ends = vec![];
    for answer in ["no", "yes"] {
        bench.accounts.download_and_sign_in(&codex);
        let step = bench.until_page("codex").await;
        assert_eq!(step.page, "https://auth.openai.com/page");
        assert_eq!(step.code, None);
        std::fs::write(home.join("go"), answer).unwrap();
        ends.push(bench.codex_ends().await);
        std::fs::remove_file(home.join("go")).unwrap();
        bench.until(|state| state.sign_ins.is_empty()).await;
    }
    let refused = "The Codex program did not sign in: you said no";
    assert_eq!(ends, [State::Failed(refused.into()), State::Done]);
    assert_eq!(bench.accounts.check(&codex).await, Ok(Who::Somebody));
    let given = std::fs::read_to_string(home.join("auth.json")).unwrap();
    assert_eq!(given.trim(), "-c cli_auth_credentials_store=\"file\" login");
}

impl Bench {
    /// Adds or changes a server of the user, and tells its name.
    fn put(&self, server: &OwnServer) -> String {
        let mut name = String::new();
        let edit = |settings: &mut Settings| name = settings.put_server(server.clone());
        self.settings.change(Box::new(edit)).unwrap();
        name
    }
}

#[tokio::test]
async fn a_server_of_the_user_answers_as_it_is_described_last() {
    let mut bench = bench(vec![Turn::Say("hello"), Turn::Say("again")]).await;
    let mut server = OwnServer {
        label: "At home".into(),
        address: "http://localhost:1/v1".into(),
        model: "hidden".into(),
        ..OwnServer::default()
    };
    server.name = bench.put(&server);
    let provider = bench.models.provider(&server.name).unwrap();
    assert!(matches!(bench.accounts.of(&provider).way(), Way::Open));
    let list = bench.models.list(&provider).await.unwrap();
    let names: Vec<_> = list.models.iter().map(|model| &model.name[..]).collect();
    assert_eq!(names, ["hidden", "large", "small"]);
    bench.say_to(provider);
    bench.ends().await;

    server.needs_key = true;
    bench.put(&server);
    let provider = bench.models.provider(&server.name).unwrap();
    let saved = bench.accounts.save_key(&provider, "at-home".into());
    saved.await.unwrap();
    bench.say_to(provider);
    bench.ends().await;
    assert_eq!(*bench.provider.signed.lock().unwrap(), ["Bearer at-home"]);
}

#[test]
fn a_removed_server_takes_the_chosen_model_with_it() {
    let mut settings = Settings::default();
    let server = OwnServer::default();
    assert!(server.check().is_err());
    let (one, two) = (
        settings.put_server(server.clone()),
        settings.put_server(server),
    );
    assert_ne!(one, two);
    settings.model = Some(ChosenModel {
        provider: one.clone(),
        name: "large".into(),
        label: "Large".into(),
        ..ChosenModel::default()
    });
    settings.remove_server(&two);
    assert!(settings.model.is_some());
    settings.remove_server(&one);
    assert_eq!(settings, Settings::default());
}
