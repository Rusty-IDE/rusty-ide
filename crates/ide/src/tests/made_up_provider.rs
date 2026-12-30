//! A provider that is only here.

use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};

use async_trait::async_trait;
use rusty_app::{
    models::{
        Account, Effort, InBrowser, Limit, Models, OfferedModel, OfferedModels, OwnServer,
        Provider, ServerSecrets, Step, TakesKey, Usage, Way, Who,
    },
    processes::SignsOfLife,
    programs::Program,
    saved::{JsonFile, Saved as _},
    settings::Settings,
};
use tokio::sync::Notify;

pub static PROGRAM: Program = Program {
    name: "tool",
    maker: "Somebody",
    version: "1",
    address: "",
    checksum: "",
    download_size: 2_000_000,
    size: 3_000_000,
    file: "",
};

/// One provider, where the user signs in with a code and needs a program for it.
#[derive(Clone, Default)]
pub struct OneProvider {
    is_signed_in: Arc<AtomicBool>,
    is_downloaded: Arc<AtomicBool>,
    /// The user entered the code.
    pub entered: Arc<Notify>,
    /// What the user entered for the providers they added, by the name of each.
    pub kept: Arc<Mutex<Vec<(String, ServerSecrets)>>>,
    /// The key for searching the web.
    pub search_key: Arc<OneKey>,
    /// They have the servers of the user.
    settings: Option<Arc<JsonFile<Settings>>>,
}

impl OneProvider {
    pub fn new(settings: Arc<JsonFile<Settings>>) -> Self {
        Self {
            settings: Some(settings),
            ..Self::default()
        }
    }

    /// The user signed in before.
    pub fn know_the_user(&self) {
        self.is_signed_in.store(true, Ordering::SeqCst);
    }
}

/// A key that is only here.
#[derive(Default)]
pub struct OneKey(pub Mutex<Option<String>>);

#[async_trait]
impl Account for OneKey {
    fn way(&self) -> Way<'_> {
        Way::Key(self)
    }

    async fn who(&self) -> Result<Who, String> {
        let key = self.0.lock().unwrap();
        Ok(key.as_ref().map_or(Who::Nobody, |_| Who::Somebody))
    }

    async fn sign_out(&self) -> Result<(), String> {
        *self.0.lock().unwrap() = None;
        Ok(())
    }
}

#[async_trait]
impl TakesKey for OneKey {
    fn place(&self) -> &'static str {
        "a pocket"
    }

    async fn save(&self, key: String) -> Result<(), String> {
        *self.0.lock().unwrap() = Some(key);
        Ok(())
    }
}

#[async_trait]
impl Account for OneProvider {
    fn way(&self) -> Way<'_> {
        Way::Browser(self)
    }

    async fn who(&self) -> Result<Who, String> {
        let is_signed_in = self.is_signed_in.load(Ordering::SeqCst);
        Ok(if is_signed_in {
            Who::Named("octocat".into())
        } else {
            Who::Nobody
        })
    }

    async fn sign_out(&self) -> Result<(), String> {
        self.is_signed_in.store(false, Ordering::SeqCst);
        Ok(())
    }
}

#[async_trait]
impl InBrowser for OneProvider {
    fn needs(&self) -> Option<&'static Program> {
        let is_there = self.is_downloaded.load(Ordering::SeqCst);
        (!is_there).then_some(&PROGRAM)
    }

    async fn download(&self, _: &SignsOfLife) -> Result<(), String> {
        self.is_downloaded.store(true, Ordering::SeqCst);
        Ok(())
    }

    async fn sign_in(&self, show: &(dyn Fn(Step) + Send + Sync)) -> Result<Who, String> {
        show(Step {
            page: "https://made.up/device".into(),
            code: Some("AB-12".into()),
        });
        self.entered.notified().await;
        self.is_signed_in.store(true, Ordering::SeqCst);
        Ok(Who::Named("octocat".into()))
    }
}

#[async_trait]
impl Models for OneProvider {
    fn providers(&self) -> Vec<Provider> {
        let own = self.settings.as_ref().map(|settings| settings.now());
        let own = own.map(|settings| settings.providers.own_servers);
        let own = own.unwrap_or_default().into_iter().map(|server| Provider {
            label: server.label.clone(),
            name: server.name.clone(),
            about: server.address.clone(),
            guide: "",
            server: Some(server),
        });
        let made_up = Provider {
            label: "Made up".into(),
            name: "made-up".into(),
            about: "Only here".into(),
            guide: "",
            server: None,
        };
        std::iter::once(made_up).chain(own).collect()
    }

    fn account(&self, _: &Provider) -> Arc<dyn Account> {
        Arc::new(self.clone())
    }

    async fn list(&self, _: &Provider) -> Result<OfferedModels, String> {
        Ok(OfferedModels {
            models: vec![OfferedModel {
                name: "small".into(),
                label: "Small".into(),
                efforts: vec![Effort::Low, Effort::High],
            }],
            suggested: Some("small".into()),
        })
    }

    async fn keep_secrets(&self, server: &OwnServer, secrets: ServerSecrets) -> Result<(), String> {
        let name = server.name.clone();
        self.kept.lock().unwrap().push((name, secrets));
        Ok(())
    }

    fn tells_usage(&self, provider: &Provider) -> bool {
        provider.server.is_none()
    }

    async fn usage(&self, _: &Provider) -> Result<Option<Usage>, String> {
        let limit = Limit {
            label: "This month".into(),
            left_percent: Some(58.),
            amounts: String::new(),
            starts_again: Some("1 Jan, 00:00".into()),
        };
        Ok(Some(Usage {
            subscription: Some("Made-up Pro".into()),
            limits: vec![limit],
        }))
    }
}
