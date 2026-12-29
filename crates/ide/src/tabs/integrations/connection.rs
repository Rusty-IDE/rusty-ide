//! One integration: who is signed in, and then its models.

use gpui_kit::{component::v_flex, *};
use rusty_app::models::{Provider, Who};

use crate::shared::Shared;

use super::{
    account::{AccountPart, Checked},
    models::ModelsPart,
};

/// See the module. It tells who is signed in, like the account in it.
pub struct Connection {
    account: Entity<AccountPart>,
    pub models: Entity<ModelsPart>,
    _follows: Subscription,
}

impl EventEmitter<Checked> for Connection {}

impl Connection {
    pub fn new(
        shared: Shared,
        provider: Provider,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let models = cx.new(|cx| ModelsPart::new(shared.clone(), provider.clone(), window, cx));
        let account = cx.new(|cx| AccountPart::new(shared, provider, window, cx));
        Self {
            _follows: cx.subscribe_in(&account, window, Self::checked),
            account,
            models,
        }
    }

    /// Shows another one.
    pub fn show(&mut self, provider: Provider, window: &mut Window, cx: &mut Context<Self>) {
        self.models
            .update(cx, |models, cx| models.show(provider.clone(), cx));
        self.account
            .update(cx, |account, cx| account.show(provider, window, cx));
    }

    fn checked(
        &mut self,
        _: &Entity<AccountPart>,
        Checked(who): &Checked,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.models.update(cx, |models, cx| {
            if *who == Who::Nobody {
                models.clear(cx);
            } else {
                models.ask(window, cx);
            }
        });
        cx.emit(Checked(who.clone()));
    }
}

impl Render for Connection {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .gap_4()
            .child(self.account.clone())
            .child(self.models.clone())
    }
}
