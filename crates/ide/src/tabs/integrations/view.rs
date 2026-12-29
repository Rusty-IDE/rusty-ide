//! Draws the page.

use gpui_kit::{
    component::{
        button::{Button, ButtonVariants as _},
        h_flex,
        tag::Tag,
        v_flex, ActiveTheme as _, IconName, Sizable as _,
    },
    prelude::FluentBuilder as _,
    TestSupportExt as _, *,
};
use rusty_app::models::{OwnServer, Provider, Way, Who};

use crate::shared::heading;

use super::{picker, IntegrationsPage};

impl IntegrationsPage {
    fn draw_default(&self, cx: &App) -> impl IntoElement {
        let model = self.shared.settings.read(cx).model.as_ref();
        let label = model.map_or("Pick a model".into(), |model| {
            let provider = self.shared.app.models.provider(&model.provider);
            let provider = provider.map_or(model.provider.clone(), |provider| provider.label);
            format!("{} · {provider}", model.label)
        });
        let shared = self.shared.clone();
        let pick = Button::new("default-model")
            .outline()
            .label(label)
            .dropdown_caret(true)
            .on_click(move |_, window, cx| picker::open(&shared, window, cx));
        h_flex()
            .p_4()
            .gap_4()
            .justify_between()
            .bg(cx.theme().sidebar)
            .border_1()
            .border_color(cx.theme().border)
            .rounded(cx.theme().radius_lg)
            .child(
                v_flex().min_w_0().child("Default model").child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child("Answers in every chat."),
                ),
            )
            .child(pick)
    }

    fn draw_list(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let providers = self.shared.app.models.providers();
        let lines: Vec<_> = providers
            .into_iter()
            .map(|provider| self.draw_line(provider, cx).into_any_element())
            .collect();
        let connect = Button::new("connect-server")
            .ghost()
            .xsmall()
            .icon(IconName::Plus)
            .label("Add a provider…")
            .on_click(cx.listener(|page, _, window, cx| page.describe_server(None, window, cx)));
        v_flex()
            .w_2_5()
            .flex_none()
            .gap_1()
            .child(
                h_flex()
                    .justify_between()
                    .child(heading("Integrations", cx))
                    .child(connect),
            )
            .children(lines)
    }

    fn draw_line(&self, provider: Provider, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let is_chosen = provider.name == self.chosen.name;
        let theme = cx.theme();
        let (hover, muted) = (theme.accent, theme.muted_foreground);
        let id = SharedString::from(format!("integration-{}", provider.name));
        h_flex()
            .id(id)
            .test_support()
            .role(Role::Button)
            .aria_label(provider.label.clone())
            .aria_selected(is_chosen)
            .px_3()
            .py_2()
            .gap_2()
            .rounded(theme.radius)
            .cursor_pointer()
            .when(is_chosen, |line| line.bg(theme.sidebar_accent))
            .hover(|line| line.bg(hover))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(div().truncate().child(provider.label.clone()))
                    .child(
                        div()
                            .truncate()
                            .text_xs()
                            .text_color(muted)
                            .child(provider.about.clone()),
                    ),
            )
            .children(self.draw_status(&provider, cx))
            .on_click(cx.listener(move |page, _, window, cx| {
                page.look_at(provider.clone(), window, cx);
            }))
    }

    /// `None` until it is known.
    fn draw_status(&self, provider: &Provider, cx: &App) -> Option<Tag> {
        let state = self.shared.state.read(cx);
        if state.sign_ins.contains_key(&provider.name) {
            return Some(Tag::info().outline().small().child("Signing in"));
        }
        let account = self.shared.app.accounts.of(provider);
        let who = state.accounts.get(&provider.name)?;
        let is_nobody = *who == Who::Nobody;
        let text = match account.way() {
            Way::Key(_) if is_nobody => "Needs a key",
            Way::Browser(_) if is_nobody => "Not signed in",
            Way::Key(_) => "Key saved",
            Way::Browser(_) => "Signed in",
            Way::Open => "Ready",
        };
        let tag = if is_nobody {
            Tag::secondary()
        } else {
            Tag::success()
        };
        Some(tag.outline().small().child(text))
    }

    fn draw_details(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let own = self.chosen.server.as_ref();
        let own = own.map(|server| Self::draw_own(server.clone(), cx));
        v_flex()
            .flex_1()
            .min_w_0()
            .p_4()
            .gap_4()
            .border_1()
            .border_color(cx.theme().border)
            .rounded(cx.theme().radius_lg)
            .child(
                h_flex()
                    .justify_between()
                    .child(div().text_lg().child(self.chosen.label.clone()))
                    .children(own),
            )
            .child(self.connection.clone())
            .child(self.usage.clone())
            .child(
                v_flex()
                    .gap_1()
                    .child(heading("Good to know", cx))
                    .child(div().text_sm().text_color(muted).child(self.chosen.guide)),
            )
    }

    /// What can be done with a provider that the user added.
    fn draw_own(server: OwnServer, cx: &mut Context<Self>) -> Div {
        let change = cx.listener(move |page, _, window, cx| {
            page.describe_server(Some(server.clone()), window, cx);
        });
        let remove = cx.listener(|page, _, window, cx| page.want_to_remove(window, cx));
        let change = Button::new("change-server")
            .small()
            .label("Change…")
            .on_click(change);
        let remove = Button::new("remove-server")
            .small()
            .ghost()
            .label("Remove…")
            .on_click(remove);
        h_flex().gap_2().child(change).child(remove)
    }
}

impl Render for IntegrationsPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = v_flex()
            .w_full()
            .max_w(rems(64.))
            .mx_auto()
            .p_6()
            .gap_6()
            .child(
                div()
                    .text_2xl()
                    .font_weight(FontWeight::BOLD)
                    .child("Integrations"),
            )
            .child(self.draw_default(cx))
            .child(
                h_flex()
                    .items_start()
                    .gap_6()
                    .child(self.draw_list(cx))
                    .child(self.draw_details(cx)),
            );
        div()
            .id("integrations")
            .size_full()
            .overflow_y_scroll()
            .child(content)
    }
}
