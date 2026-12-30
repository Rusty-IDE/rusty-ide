//! Draws the form.

use gpui_kit::{
    component::{
        button::{Button, ButtonVariants as _},
        h_flex,
        input::Input,
        select::Select,
        v_flex, ActiveTheme as _, Disableable as _, IconName, Sizable as _,
    },
    *,
};
use rusty_app::mcp::QuestionKind;

use crate::shared::field;

use super::McpForm;

impl McpForm {
    /// What is different for each kind of server.
    fn draw_questions(&self) -> impl IntoElement {
        let questions = self.form.questions.iter().zip(&self.answers);
        let questions = questions.map(|(question, answer)| {
            let id = SharedString::from(format!("mcp-{}", question.name));
            let input = Input::new(answer).id(id);
            field(question.label, question.hint).child(if question.kind == QuestionKind::Secret {
                input.mask_toggle()
            } else {
                input
            })
        });
        let added = self.form.adds.map(|what| {
            let label = if what == "header" {
                "Headers"
            } else {
                "Variables"
            };
            let hint = "Their values are kept in the key store of the system, and nowhere else.";
            field(label, hint).child(self.lines.clone())
        });
        v_flex().gap_4().children(questions).children(added)
    }

    /// Only a new server can choose what it is and how it is called.
    fn draw_choice(&self, cx: &App) -> impl IntoElement {
        let is_new = self.known.is_none();
        let kind = is_new.then(|| field("Kind", "").child(Select::new(&self.forms)));
        let name = is_new.then(|| {
            field(
                "Name",
                "The agent sees it, too. It cannot be changed later.",
            )
            .child(Input::new(&self.name).id("mcp-name"))
        });
        let about = div()
            .text_sm()
            .text_color(cx.theme().muted_foreground)
            .child(self.form.about);
        v_flex().gap_4().children(kind).child(about).children(name)
    }

    fn draw_bottom(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let tokens = self.form.token_page.map(|page| {
            Button::new("mcp-token-page")
                .ghost()
                .small()
                .icon(IconName::ExternalLink)
                .label("Get a token")
                .on_click(move |_, _, cx| cx.open_url(page))
        });
        let save = Button::new("save-mcp-server")
            .primary()
            .label("Save")
            .disabled(self.works)
            .on_click(cx.listener(|form, _, _, cx| form.save(cx)));
        h_flex()
            .justify_between()
            .child(div().children(tokens))
            .child(save)
    }
}

impl Render for McpForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let problem = self.problem.clone();
        let problem = problem.map(|why| div().text_sm().text_color(cx.theme().danger).child(why));
        v_flex()
            .gap_4()
            .child(self.draw_choice(cx))
            .child(self.draw_questions())
            .children(problem)
            .child(self.draw_bottom(cx))
    }
}
