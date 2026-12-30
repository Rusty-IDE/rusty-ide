//! Every integration with models: who is signed in, which models there are, and how much of a subscription is used.
//!
//! - `view.rs` draws the page: the default model, the list, and the integration the user looks at.
//! - `account/` is for signing in, and `models.rs` tells whether its models are known.
//! - `usage.rs` shows how much of a subscription is used, here and in the title bar, and `server/` is the form for a provider that the user adds.

mod account;
mod models;
mod server;
mod tab;
pub mod usage;
mod view;

use gpui_kit::{component::WindowExt as _, *};
use rusty_app::models::{OwnServer, PickedModel, Provider, Who};

use crate::{
    model_picker::{ModelPicker, Setting},
    shared::Shared,
};

use self::{
    account::{AccountPart, Checked},
    server::{ServerForm, ServerSaved},
};

/// See the module.
pub struct IntegrationsPage {
    shared: Shared,
    /// The one the user looks at.
    chosen: Provider,
    default_model: Entity<ModelPicker>,
    account: Entity<AccountPart>,
    _follows: [Subscription; 3],
}

impl IntegrationsPage {
    /// Begins with the integration the user wants to see, or that of the default model.
    pub fn new(shared: Shared, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let chosen = wanted(&shared, cx).unwrap_or_else(|| default_provider(&shared, cx));
        let account = cx.new(|cx| AccountPart::new(shared.clone(), chosen.clone(), window, cx));
        let follows = [
            cx.observe_in(&shared.settings, window, Self::settings_changed),
            cx.observe_in(&shared.state, window, |page, _, window, cx| {
                if let Some(provider) = wanted(&page.shared, cx) {
                    page.look_at(provider, window, cx);
                }
                cx.notify();
            }),
            cx.subscribe(&account, |page, _, Checked(who), _| {
                let usages = &page.shared.app.usages;
                if *who != Who::Nobody && page.shared.app.models.tells_usage(&page.chosen) {
                    usages.ask(&page.chosen);
                }
            }),
        ];
        Self {
            default_model: Setting::DEFAULT.picker(&shared, window, cx),
            shared,
            chosen,
            account,
            _follows: follows,
        }
    }

    fn look_at(&mut self, provider: Provider, window: &mut Window, cx: &mut Context<Self>) {
        self.account.update(cx, |account, cx| {
            account.show(provider.clone(), window, cx);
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
            Err(_) => self.look_at(default_provider(&self.shared, cx), window, cx),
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

/// The one that somebody wants to show here. It is taken out, so it is shown once.
fn wanted(shared: &Shared, cx: &App) -> Option<Provider> {
    let name = shared.state.read(cx).show_provider.clone()?;
    shared
        .app
        .state
        .change(|state| drop(state.show_provider.take()));
    shared.app.models.provider(&name).ok()
}

/// The provider of the default model, or the first one.
fn default_provider(shared: &Shared, cx: &App) -> Provider {
    let models = &shared.app.models;
    let default = shared.settings.read(cx).model.as_ref();
    let default = default.and_then(PickedModel::one);
    let provider = default.and_then(|model| models.provider(&model.provider).ok());
    provider.unwrap_or_else(|| models.providers().swap_remove(0))
}
