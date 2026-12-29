//! Draws an account.

use gpui_kit::{
    component::{
        alert::Alert,
        button::{Button, ButtonVariants as _},
        h_flex,
        input::{Input, InputContentType},
        spinner::Spinner,
        v_flex, ActiveTheme as _, Sizable as _,
    },
    *,
};
use rusty_app::{
    models::{Step, Way, Who},
    processes::State,
};

use crate::shared::field;

use super::AccountPart;

impl AccountPart {
    /// Who is signed in, and a button to change that.
    fn draw_who(&self, cx: &mut Context<Self>) -> Div {
        if let Way::Open = self.account.way() {
            return div().text_sm().child("It wants no sign-in.");
        }
        let has_key = matches!(self.account.way(), Way::Key(_));
        let who = match &self.who {
            None => "Looking who is signed in…".into(),
            Some(Who::Nobody) if has_key => "No key is saved.".into(),
            Some(Who::Somebody) if has_key => "A key is saved.".into(),
            Some(Who::Nobody) => "Nobody is signed in.".into(),
            Some(Who::Somebody) => "You are signed in.".into(),
            Some(Who::Named(name)) => format!("You are signed in as {name}."),
        };
        let is_known = !matches!(self.who, None | Some(Who::Nobody));
        let sign_out = is_known.then(|| {
            let label = if has_key {
                "Remove the key"
            } else {
                "Sign out"
            };
            let sign_out = cx.listener(|part, _, _, cx| part.sign_out(cx));
            Button::new("sign-out")
                .ghost()
                .small()
                .label(label)
                .on_click(sign_out)
        });
        h_flex()
            .justify_between()
            .text_sm()
            .child(who)
            .children(sign_out)
    }

    /// What the user needs to sign in.
    fn draw_way(&self, cx: &mut Context<Self>) -> Div {
        match self.account.way() {
            Way::Key(takes) => self.draw_key(takes.place(), cx),
            Way::Browser(_) => self.draw_browser(cx),
            Way::Open => div(),
        }
    }

    fn draw_key(&self, place: &str, cx: &mut Context<Self>) -> Div {
        let save = cx.listener(|part, _, window, cx| part.save_key(window, cx));
        field("API key", &format!("It is saved in {place}.")).child(
            h_flex()
                .gap_2()
                .child(
                    Input::new(&self.key)
                        .content_type(InputContentType::Password)
                        .aria_label("API key"),
                )
                .child(Button::new("save-key").label("Save").on_click(save)),
        )
    }

    fn draw_browser(&self, cx: &mut Context<Self>) -> Div {
        let step = self.shared.state.read(cx).sign_ins.get(&self.provider.name);
        if let Some(step) = step.cloned() {
            return self.draw_step(step, cx);
        }
        if self.signs_in {
            let how_far = self.last_sign_in(cx).map(|one| one.how_far.clone());
            return h_flex()
                .gap_2()
                .text_sm()
                .child(Spinner::new().small())
                .child(div().flex_1().children(how_far))
                .child(self.draw_cancel());
        }
        let label = match self.who {
            None => return div(),
            Some(Who::Nobody) => "Sign in",
            Some(_) => "Sign in again",
        };
        let sign_in = cx.listener(|part, _, window, cx| part.want_to_sign_in(window, cx));
        h_flex().child(Button::new("sign-in").label(label).on_click(sign_in))
    }

    /// What the user has to do in the browser.
    fn draw_step(&self, step: Step, cx: &App) -> Div {
        let code = step.code.clone().map(|code| {
            div()
                .id("code")
                .aria_label(code.clone())
                .font_family(cx.theme().mono_font_family.clone())
                .text_xl()
                .font_weight(FontWeight::BOLD)
                .child(code)
        });
        let (hint, label) = match code {
            Some(_) => (
                "Enter this code in the browser:",
                "Copy the code and open the page",
            ),
            None => (
                "Sign in on the page that opened in your browser.",
                "Open the page again",
            ),
        };
        let open = Button::new("open-page")
            .primary()
            .label(label)
            .on_click(move |_, _, cx| {
                if let Some(code) = &step.code {
                    cx.write_to_clipboard(ClipboardItem::new_string(code.clone()));
                }
                cx.open_url(&step.page);
            });
        v_flex()
            .gap_3()
            .p_3()
            .border_1()
            .border_color(cx.theme().border)
            .rounded(cx.theme().radius)
            .child(div().text_sm().child(hint))
            .children(code)
            .child(h_flex().gap_2().child(open).child(self.draw_cancel()))
    }

    fn draw_cancel(&self) -> Button {
        let (accounts, provider) = (self.shared.app.accounts.clone(), self.provider.clone());
        Button::new("cancel-sign-in")
            .label("Cancel")
            .on_click(move |_, _, _| accounts.cancel(&provider))
    }
}

impl Render for AccountPart {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let failed = match self.last_sign_in(cx).map(|one| &one.state) {
            Some(State::Failed(why)) => Some(why.clone()),
            _ => None,
        };
        let problem = self.problem.clone().or(failed);
        v_flex()
            .gap_2()
            .child(self.draw_who(cx))
            .child(self.draw_way(cx))
            .children(problem.map(|why| Alert::warning("account-problem", why)))
    }
}
