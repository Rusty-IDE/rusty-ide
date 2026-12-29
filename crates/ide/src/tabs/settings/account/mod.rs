//! The user's account with one provider: who is signed in, and signing in and out. `view.rs` draws it.
//!
//! It knows only the interface [`Account`], and draws what the [`Way`] of the account needs.

mod view;

use std::{future::Future, sync::Arc};

use gpui_kit::{
    component::{
        input::{InputEvent, InputState},
        WindowExt as _,
    },
    *,
};
use rusty_app::{
    models::{Account, Accounts, Provider, Way, Who},
    processes::{Shown, State},
};

use crate::shared::{follow, Shared};

/// The user signed in or out, or nobody knew before who is signed in.
pub struct Checked(pub Who);

/// See the module.
pub struct AccountPart {
    shared: Shared,
    provider: &'static Provider,
    account: Arc<dyn Account>,
    /// `None` until that is known.
    who: Option<Who>,
    key: Entity<InputState>,
    problem: Option<String>,
    processes: Entity<Vec<Shown>>,
    /// Whether a sign-in goes on.
    signs_in: bool,
    /// What the user wants. A new wish ends the old one.
    works: Task<()>,
    _follows: [Subscription; 3],
}

/// Something the user has to agree to.
struct Question {
    title: String,
    description: String,
    /// What the button says that agrees.
    yes: &'static str,
}

impl EventEmitter<Checked> for AccountPart {}

impl AccountPart {
    pub fn new(
        shared: Shared,
        provider: &'static Provider,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let key = cx.new(|cx| {
            InputState::new(window, cx)
                .masked(true)
                .placeholder("A new key replaces the saved one")
        });
        let processes = follow(shared.app.processes.shown(), cx);
        let follows = [
            cx.observe(&processes, |part, _, cx| part.follow_sign_in(cx)),
            cx.observe(&shared.state, |_, _, cx| cx.notify()),
            cx.subscribe_in(&key, window, |part, _, event, window, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    part.save_key(window, cx);
                }
            }),
        ];
        let mut part = Self {
            account: shared.app.accounts.of(provider),
            shared,
            provider,
            who: None,
            key,
            problem: None,
            processes,
            signs_in: false,
            works: Task::ready(()),
            _follows: follows,
        };
        part.signs_in = part.sign_in_is(&State::Working, cx);
        part.check(cx);
        part
    }

    /// Shows the account with another provider.
    pub fn show(
        &mut self,
        provider: &'static Provider,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.provider = provider;
        self.account = self.shared.app.accounts.of(provider);
        self.who = None;
        self.signs_in = self.sign_in_is(&State::Working, cx);
        self.clear_key(window, cx);
        self.check(cx);
    }

    fn check(&mut self, cx: &mut Context<Self>) {
        let (accounts, provider) = (self.shared.app.accounts.clone(), self.provider);
        self.work(async move { accounts.check(provider).await }, cx);
    }

    fn save_key(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let key = self.key.read(cx).value().trim().to_owned();
        if key.is_empty() {
            return;
        }
        self.clear_key(window, cx);
        let (accounts, provider) = (self.shared.app.accounts.clone(), self.provider);
        let saved = async move {
            accounts.save_key(provider, key).await?;
            Ok(Who::Somebody)
        };
        self.work(saved, cx);
    }

    fn clear_key(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.key.update(cx, |key, cx| key.set_value("", window, cx));
    }

    /// Asks first when a program has to be downloaded for it.
    fn want_to_sign_in(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let needs = match self.account.way() {
            Way::Browser(browser) => browser.needs(),
            Way::Key(_) => None,
        };
        let Some(program) = needs else {
            self.sign_in(Accounts::sign_in, cx);
            return;
        };
        let megabytes = |bytes: u64| bytes / 1_000_000;
        let question = Question {
            title: format!("Download the {} program?", self.provider.label),
            description: format!(
                "Signing in needs this program of {}. It is a download of {} MB, and takes {} MB on this computer. Rusty uses \
                 it only to sign in.",
                program.maker,
                megabytes(program.download_size),
                megabytes(program.size),
            ),
            yes: "Download and sign in",
        };
        self.ask(question, window, cx, |part, cx| {
            part.sign_in(Accounts::download_and_sign_in, cx);
        });
    }

    fn sign_in(&mut self, how: fn(&Accounts, &'static Provider), cx: &mut Context<Self>) {
        how(&self.shared.app.accounts, self.provider);
        self.signs_in = true;
        cx.notify();
    }

    /// Asks first when that ends something else.
    fn want_to_sign_out(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(also) = self.account.sign_out_also() else {
            self.sign_out(cx);
            return;
        };
        let question = Question {
            title: format!("Sign out of {}?", self.provider.label),
            description: also.into(),
            yes: "Sign out",
        };
        self.ask(question, window, cx, Self::sign_out);
    }

    fn ask(
        &self,
        question: Question,
        window: &mut Window,
        cx: &mut Context<Self>,
        then: fn(&mut Self, &mut Context<Self>),
    ) {
        let part = cx.entity();
        window.open_alert_dialog(cx, move |dialog, _, _| {
            let part = part.clone();
            dialog
                .confirm()
                .title(question.title.clone())
                .description(question.description.clone())
                .ok_text(question.yes)
                .on_ok(move |_, _, cx| {
                    part.update(cx, then);
                    true
                })
        });
    }

    fn sign_out(&mut self, cx: &mut Context<Self>) {
        let (accounts, provider) = (self.shared.app.accounts.clone(), self.provider);
        let signed_out = async move {
            accounts.sign_out(provider).await?;
            Ok(Who::Nobody)
        };
        self.work(signed_out, cx);
    }

    /// Does something that ends with who is signed in.
    fn work(
        &mut self,
        work: impl Future<Output = Result<Who, String>> + 'static,
        cx: &mut Context<Self>,
    ) {
        self.problem = None;
        self.works = cx.spawn(async move |part, cx| {
            let done = work.await;
            let shown = part.update(cx, |part, cx| {
                match done {
                    Ok(who) => {
                        part.who = Some(who.clone());
                        cx.emit(Checked(who));
                    }
                    Err(why) => part.problem = Some(why),
                }
                cx.notify();
            });
            // The dialog may be closed already.
            drop(shown);
        });
        cx.notify();
    }

    /// Looks again who is signed in when a sign-in ended.
    fn follow_sign_in(&mut self, cx: &mut Context<Self>) {
        let signs_in = self.sign_in_is(&State::Working, cx);
        if self.signs_in && !signs_in {
            self.check(cx);
        }
        self.signs_in = signs_in;
        cx.notify();
    }

    fn sign_in_is(&self, state: &State, cx: &App) -> bool {
        self.last_sign_in(cx).is_some_and(|one| one.state == *state)
    }

    fn last_sign_in<'a>(&self, cx: &'a App) -> Option<&'a Shown> {
        let mut all = self.processes.read(cx).iter();
        all.find(|one| one.name == self.provider.label)
    }
}
