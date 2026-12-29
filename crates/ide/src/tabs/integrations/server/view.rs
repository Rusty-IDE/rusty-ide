//! Draws the form.

use gpui_kit::{
    component::{
        button::{Button, ButtonVariants as _},
        checkbox::Checkbox,
        h_flex,
        input::Input,
        select::Select,
        v_flex, ActiveTheme as _, Disableable as _, IconName, Sizable as _,
    },
    *,
};

use crate::shared::field;

use super::ServerForm;

impl ServerForm {
    fn draw_key(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let needs_key = Checkbox::new("needs-key")
            .label("It wants an API key")
            .checked(self.server.needs_key)
            .on_change(cx.listener(|form, needs_key, _, cx| {
                form.server.needs_key = *needs_key;
                cx.notify();
            }));
        let key = self.server.needs_key.then(|| {
            field(
                "API key",
                "Kept in the key store of the system, and nowhere else.",
            )
            .child(Input::new(&self.key).id("server-key").mask_toggle())
        });
        v_flex().gap_4().child(needs_key).children(key)
    }

    /// What most do not need.
    fn draw_more(&self) -> impl IntoElement {
        let key_header = self.server.needs_key.then(|| {
            let hint = "Only when the key goes into a header of its own, such as api-key.";
            field("Header for the key", hint)
                .child(Input::new(&self.key_header).id("server-key-header"))
        });
        v_flex()
            .gap_4()
            .child(
                field(
                    "Context window",
                    "How many tokens its models can read. Empty when you do not know.",
                )
                .child(Input::new(&self.window).id("server-window")),
            )
            .child(
                field("Model", "Only when it does not list its models.")
                    .child(Input::new(&self.model).id("server-model")),
            )
            .children(key_header)
            .child(
                field(
                    "More headers",
                    "Sent with every request. Their values are kept like the key.",
                )
                .child(self.headers.clone()),
            )
    }

    fn draw_bottom(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let save = Button::new("save-server")
            .primary()
            .label("Save")
            .disabled(self.works)
            .on_click(cx.listener(|form, _, _, cx| form.save(cx)));
        let icon = if self.shows_more {
            IconName::ChevronDown
        } else {
            IconName::ChevronRight
        };
        let more = Button::new("more-settings")
            .ghost()
            .small()
            .icon(icon)
            .label("More settings")
            .on_click(cx.listener(|form, _, _, cx| {
                form.shows_more = !form.shows_more;
                cx.notify();
            }));
        h_flex().justify_between().child(more).child(save)
    }
}

impl Render for ServerForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let problem = self.problem.clone();
        let problem = problem.map(|why| div().text_sm().text_color(cx.theme().danger).child(why));
        let fields = v_flex()
            .gap_4()
            .child(field("Kind", "").child(Select::new(&self.kinds)))
            .child(field("Name", "").child(Input::new(&self.label).id("server-label")))
            .child(
                field(
                    "Address",
                    "Where its API begins, mostly with /v1 at the end.",
                )
                .child(Input::new(&self.address).id("server-address")),
            )
            .child(self.draw_key(cx))
            .children(self.shows_more.then(|| self.draw_more()));
        v_flex()
            .gap_4()
            .child(fields)
            .children(problem)
            .child(self.draw_bottom(cx))
    }
}
