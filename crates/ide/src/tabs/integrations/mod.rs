//! Every integration with models: who is signed in, which models there are, and how much of a subscription is used.
//!
//! - `view.rs` draws the page: the default model, the list, and the integration the user looks at.
//! - `connection.rs` is one integration: `account/` for signing in, and `models.rs` for its models. `picker.rs` shows the
//!   same in a dialog, which a chat and the settings open, too.
//! - `usage.rs` shows how much of a subscription is used, and `server/` is the form for a provider that the user adds.

mod account;
mod connection;
mod models;
pub mod picker;
mod server;
mod tab;
mod usage;
mod view;

use gpui_kit::{component::WindowExt as _, *};
use rusty_app::models::{OwnServer, Provider};

use crate::shared::Shared;

use self::{
    account::Checked,
    connection::Connection,
    server::{ServerForm, ServerSaved},
    usage::UsagePart,
};

/// See the module.
pub struct IntegrationsPage {
    shared: Shared,
    /// The one the user looks at.
    chosen: Provider,
    connection: Entity<Connection>,
    usage: Entity<UsagePart>,
    _follows: [Subscription; 3],
}

impl IntegrationsPage {
    /// Begins with the integration of the default model.
    pub fn new(shared: Shared, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let chosen = picker::default_provider(&shared, cx);
        let connection = cx.new(|cx| Connection::new(shared.clone(), chosen.clone(), window, cx));
        let usage = cx.new(|_| UsagePart::new(shared.clone()));
        let follows = [
            cx.observe_in(&shared.settings, window, Self::settings_changed),
            cx.observe(&shared.state, |_, _, cx| cx.notify()),
            cx.subscribe(&connection, |page, _, Checked(who), cx| {
                let provider = page.chosen.clone();
                page.usage
                    .update(cx, |usage, cx| usage.ask(&provider, who, cx));
            }),
        ];
        let page = Self {
            shared,
            chosen,
            connection,
            usage,
            _follows: follows,
        };
        page.check_all(cx);
        page
    }

    /// Looks who is signed in everywhere, for the list. This computer knows it, so nobody is asked.
    fn check_all(&self, cx: &mut Context<Self>) {
        let accounts = self.shared.app.accounts.clone();
        let providers = self.shared.app.models.providers();
        cx.spawn(async move |_, _| {
            for provider in providers {
                // What does not work is shown when the user looks at that one.
                drop(accounts.check(&provider).await);
            }
        })
        .detach();
    }

    fn look_at(&mut self, provider: Provider, window: &mut Window, cx: &mut Context<Self>) {
        self.usage.update(cx, |usage, cx| usage.clear(cx));
        self.connection.update(cx, |connection, cx| {
            connection.show(provider.clone(), window, cx);
        });
        self.chosen = provider;
        cx.notify();
    }

    /// The server the user looks at may be described differently now, or be gone.
    fn settings_changed(
        &mut self,
        _: Entity<rusty_app::settings::Settings>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let now = self.shared.app.models.provider(&self.chosen.name);
        match now {
            Ok(same) if same == self.chosen => cx.notify(),
            Ok(changed) => self.look_at(changed, window, cx),
            Err(_) => self.look_at(picker::default_provider(&self.shared, cx), window, cx),
        }
    }

    /// Opens the form, for a new server when none is known.
    fn describe_server(
        &self,
        known: Option<OwnServer>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let title = match known {
            None => "Add a provider",
            Some(_) => "Change the provider",
        };
        let form = cx.new(|cx| ServerForm::new(self.shared.clone(), known, window, cx));
        let saved = cx.subscribe_in(&form, window, |page, _, saved: &ServerSaved, window, cx| {
            if let Ok(provider) = page.shared.app.models.provider(&saved.0) {
                page.look_at(provider, window, cx);
            }
            window.close_dialog(cx);
        });
        // It lives as long as the form.
        saved.detach();
        window.open_dialog(cx, move |dialog, _, _| {
            dialog.title(title).w(px(480.)).child(form.clone())
        });
    }

    fn want_to_remove(&self, window: &mut Window, cx: &mut Context<Self>) {
        let (page, provider) = (cx.entity(), self.chosen.clone());
        window.open_alert_dialog(cx, move |dialog, _, _| {
            let (page, provider) = (page.clone(), provider.clone());
            dialog
                .confirm()
                .title(format!("Remove “{}”?", provider.label))
                .description("Its key is removed, too. The chats with it stay.")
                .ok_text("Remove")
                .on_ok(move |_, _, cx| {
                    page.update(cx, |page, cx| page.remove(provider.clone(), cx));
                    true
                })
        });
    }

    /// Its secrets go first, so none is left without a provider.
    fn remove(&self, provider: Provider, cx: &mut Context<Self>) {
        let (shared, accounts) = (self.shared.clone(), self.shared.app.accounts.clone());
        let models = shared.app.models.clone();
        cx.spawn(async move |_, cx| {
            let forgotten = match &provider.server {
                Some(server) => models.keep_secrets(server, server.nothing_left()).await,
                None => Ok(()),
            };
            let signed_out = match forgotten {
                Ok(()) => accounts.sign_out(&provider).await,
                failed => failed,
            };
            cx.update(|cx| match signed_out {
                Ok(()) => {
                    shared.change_settings(|settings| settings.remove_server(&provider.name), cx);
                }
                Err(why) => shared.tell(why, cx),
            });
        })
        .detach();
    }
}
