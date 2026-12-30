//! The providers that the user adds.

use std::{
    future::Future,
    pin::pin,
    sync::Arc,
    task::{Context, Poll, Wake, Waker},
    thread::{self, Thread},
};

use tokio::sync::oneshot;

use crate::{
    models::{ChosenModel, KeyWish, Models as _, OwnServer, PickedModel, ServerSecrets, Way, Who},
    saved::Saved as _,
    settings::Settings,
};

use super::{bench, Bench, Turn};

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
    assert_eq!(
        *bench.provider.signed.lock().unwrap(),
        ["authorization: Bearer at-home"]
    );
}

#[tokio::test]
async fn a_provider_of_the_user_gets_its_key_and_headers() {
    let mut bench = bench(vec![Turn::Say("hello"), Turn::Say("again")]).await;
    let mut server = OwnServer {
        label: "Company".into(),
        address: "http://localhost:1/v1/models/".into(),
        needs_key: true,
        key_header: "api-key".into(),
        headers: vec!["X-Org".into()],
        ..OwnServer::default()
    }
    .tidied();
    assert_eq!(server.address, "http://localhost:1/v1");
    server.name = bench.put(&server);
    let secrets = ServerSecrets {
        key: KeyWish::Replace("mine".into()),
        headers: vec![("X-Org".into(), "org".into())],
        ..ServerSecrets::default()
    };
    bench.models.keep_secrets(&server, secrets).await.unwrap();
    let provider = bench.models.provider(&server.name).unwrap();
    bench.say_to(provider.clone());
    bench.ends().await;
    let sent = bench.provider.signed.lock().unwrap().clone();
    assert_eq!(sent, ["api-key: mine", "X-Org: org"]);

    // Without a key nothing is left of it.
    let mut secrets = server.nothing_left();
    secrets.key = KeyWish::Forget;
    bench.models.keep_secrets(&server, secrets).await.unwrap();
    assert_eq!(bench.accounts.check(&provider).await, Ok(Who::Nobody));
    let header = server.credential_of("x-org");
    assert_eq!(bench.models.keys.who(&header).await, Ok(Who::Nobody));
}

/// Wakes a thread that waits.
struct Unpark(Thread);

impl Wake for Unpark {
    fn wake(self: Arc<Self>) {
        self.0.unpark();
    }
}

/// Waits like the window does, on a thread that is not one of Tokio.
fn wait_like_the_window<T>(work: impl Future<Output = T>) -> T {
    let mut work = pin!(work);
    let waker = Waker::from(Arc::new(Unpark(thread::current())));
    loop {
        match work.as_mut().poll(&mut Context::from_waker(&waker)) {
            Poll::Ready(done) => return done,
            Poll::Pending => thread::park(),
        }
    }
}

#[tokio::test]
async fn the_window_can_save_a_key() {
    let bench = bench(vec![]).await;
    let (models, (done, saved)) = (bench.models.clone(), oneshot::channel());
    thread::spawn(move || {
        let secrets = ServerSecrets {
            key: KeyWish::Replace("mine".into()),
            ..ServerSecrets::default()
        };
        let server = OwnServer::default();
        let kept = wait_like_the_window(models.keep_secrets(&server, secrets));
        done.send(kept).unwrap();
    });
    assert_eq!(saved.await.unwrap(), Ok(()));
}

#[test]
fn wrong_headers_are_told() {
    let server = OwnServer {
        label: "a".into(),
        address: "https://a".into(),
        needs_key: true,
        ..OwnServer::default()
    };
    server.check().unwrap();
    for headers in [vec!["two words"], vec!["a", "A"], vec!["Authorization"]] {
        let headers = headers.into_iter().map(Into::into).collect();
        let wrong = OwnServer {
            headers,
            ..server.clone()
        };
        wrong.check().unwrap_err();
    }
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
    settings.model = Some(PickedModel::One(ChosenModel {
        provider: one.clone(),
        name: "large".into(),
        label: "Large".into(),
        ..ChosenModel::default()
    }));
    settings.remove_server(&two);
    assert!(settings.model.is_some());
    settings.remove_server(&one);
    assert_eq!(settings, Settings::default());
}
