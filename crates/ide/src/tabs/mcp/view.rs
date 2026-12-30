//! Draws the page.

use std::path::Path;

use gpui_kit::{
    component::{
        button::{Button, ButtonVariants as _},
        h_flex,
        menu::{DropdownMenu as _, PopupMenu, PopupMenuItem},
        tag::Tag,
        v_flex, ActiveTheme as _, IconName, Sizable as _,
    },
    prelude::FluentBuilder as _,
    TestSupportExt as _, *,
};
use rusty_app::mcp::{Answer, Form, McpServer};

use crate::shared::{heading, name_of};

use super::McpPage;

const ABOUT: &str = "An MCP server gives the agent more tools, such as the issues in Jira. These servers are only for this \
    project. The agent uses their tools without asking you, and in plan mode only those that change nothing.";

impl McpPage {
    fn draw_top(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let add = Button::new("add-mcp-server")
            .primary()
            .icon(IconName::Plus)
            .label("Add a server…")
            .on_click(cx.listener(|page, _, window, cx| page.describe(None, window, cx)));
        v_flex()
            .gap_3()
            .child(
                div()
                    .text_2xl()
                    .font_weight(FontWeight::BOLD)
                    .child("MCP servers"),
            )
            .child(div().text_color(cx.theme().muted_foreground).child(ABOUT))
            .child(h_flex().gap_2().child(add).children(self.draw_copy(cx)))
    }

    /// `None` when no other project has servers.
    fn draw_copy(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let others = self.servers.others();
        let page = cx.entity();
        let menu = move |menu: PopupMenu, _: &mut Window, _: &mut Context<PopupMenu>| {
            let lines = others.iter().map(|other| copy_line(other, page.clone()));
            lines.fold(menu, PopupMenu::item)
        };
        (!self.servers.others().is_empty()).then(|| {
            Button::new("copy-mcp-servers")
                .label("Copy from another project")
                .dropdown_menu(menu)
        })
    }

    fn draw_list(&self, chosen: &McpServer, cx: &mut Context<Self>) -> impl IntoElement {
        let lines: Vec<_> = self
            .servers
            .all()
            .iter()
            .map(|server| self.draw_line(server, chosen, cx).into_any_element())
            .collect();
        v_flex()
            .w_2_5()
            .flex_none()
            .gap_1()
            .child(heading("In this project", cx))
            .children(lines)
    }

    fn draw_line(
        &self,
        server: &McpServer,
        chosen: &McpServer,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let is_chosen = server.name == chosen.name;
        let theme = cx.theme();
        let (hover, muted) = (theme.accent, theme.muted_foreground);
        let name = server.name.clone();
        h_flex()
            .id(SharedString::from(format!("mcp-{name}")))
            .test_support()
            .role(Role::Button)
            .aria_label(name.clone())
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
                    .child(div().truncate().child(name.clone()))
                    .child(
                        div()
                            .truncate()
                            .text_xs()
                            .text_color(muted)
                            .child(Form::of(server).label),
                    ),
            )
            .child(self.draw_status(server, cx))
            .on_click(cx.listener(move |page, _, _, cx| {
                page.chosen = Some(name.clone());
                cx.notify();
            }))
    }

    pub(super) fn draw_status(&self, server: &McpServer, cx: &App) -> Tag {
        let answer = self.answers.read(cx).get(&server.name);
        let (tag, text) = match answer {
            _ if !server.is_on => (Tag::secondary(), "Off".into()),
            None => (Tag::secondary(), "Not asked yet".into()),
            Some(Answer::Waiting) => (Tag::info(), "Connecting…".into()),
            Some(Answer::Works(tools)) if tools.len() == 1 => (Tag::success(), "1 tool".into()),
            Some(Answer::Works(tools)) => (Tag::success(), format!("{} tools", tools.len())),
            Some(Answer::Fails(_)) => (Tag::danger(), "Does not work".into()),
        };
        tag.outline().small().child(text)
    }
}

fn copy_line(other: &Path, page: Entity<McpPage>) -> PopupMenuItem {
    let folder = other.to_owned();
    PopupMenuItem::new(name_of(other)).on_click(move |_, _, cx| {
        page.update(cx, |page, cx| {
            let (servers, folder) = (page.servers.clone(), folder.clone());
            page.tell_problems(async move { servers.copy_from(folder).await }, cx);
        });
    })
}

impl Render for McpPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let servers = match self.chosen() {
            Some(chosen) => h_flex()
                .items_start()
                .gap_6()
                .child(self.draw_list(&chosen, cx))
                .child(self.draw_details(&chosen, cx)),
            None => div()
                .text_color(cx.theme().muted_foreground)
                .child("This project has none yet."),
        };
        let content = v_flex()
            .w_full()
            .max_w(rems(64.))
            .mx_auto()
            .p_6()
            .gap_6()
            .child(self.draw_top(cx))
            .child(servers);
        div()
            .id("mcp-servers")
            .size_full()
            .overflow_y_scroll()
            .child(content)
    }
}
