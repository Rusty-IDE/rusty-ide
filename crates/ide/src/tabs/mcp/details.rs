//! Draws the server the user looks at.

use gpui_kit::{
    component::{
        alert::Alert,
        button::{Button, ButtonVariants as _},
        h_flex,
        switch::Switch,
        tag::Tag,
        v_flex, ActiveTheme as _, Disableable as _, Sizable as _,
    },
    *,
};
use rusty_app::mcp::{Answer, McpServer, OfferedTool};

use crate::shared::heading;

use super::McpPage;

impl McpPage {
    pub(super) fn draw_details(
        &self,
        server: &McpServer,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let answer = self.answers.read(cx).get(&server.name).cloned();
        let answer = answer.filter(|_| server.is_on);
        let answer = answer.and_then(|answer| match answer {
            Answer::Waiting => None,
            Answer::Works(tools) => Some(draw_tools(&tools, cx).into_any_element()),
            Answer::Fails(why) => Some(
                Alert::error("mcp-problem", format!("The connection failed: {why}"))
                    .into_any_element(),
            ),
        });
        v_flex()
            .flex_1()
            .min_w_0()
            .p_4()
            .gap_4()
            .border_1()
            .border_color(cx.theme().border)
            .rounded(cx.theme().radius_lg)
            .child(self.draw_name(server, cx))
            .child(
                div()
                    .font_family(cx.theme().mono_font_family.clone())
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(server.reach.label()),
            )
            .child(self.draw_buttons(server, cx))
            .children(answer)
    }

    fn draw_name(&self, server: &McpServer, cx: &mut Context<Self>) -> impl IntoElement {
        let name = server.name.clone();
        let switch = Switch::new("mcp-on")
            .checked(server.is_on)
            .on_click(cx.listener(move |page, _, _, cx| {
                if let Err(why) = page.servers.switch(&name) {
                    page.shared.tell(why, cx);
                }
            }));
        h_flex()
            .justify_between()
            .child(div().text_lg().child(server.name.clone()))
            .child(
                h_flex()
                    .gap_3()
                    .child(self.draw_status(server, cx))
                    .child(switch),
            )
    }

    fn draw_buttons(&self, server: &McpServer, cx: &mut Context<Self>) -> impl IntoElement {
        let is_waiting = self.answers.read(cx).get(&server.name) == Some(&Answer::Waiting);
        let (asked, removed) = (server.name.clone(), server.name.clone());
        let test = Button::new("test-mcp-server")
            .small()
            .label("Test")
            .disabled(is_waiting || !server.is_on)
            .on_click(cx.listener(move |page, _, _, _| page.servers.ask(&asked)));
        let known = server.clone();
        let change = Button::new("change-mcp-server")
            .small()
            .label("Change…")
            .on_click(cx.listener(move |page, _, window, cx| {
                page.describe(Some(known.clone()), window, cx);
            }));
        let remove = Button::new("remove-mcp-server")
            .small()
            .ghost()
            .label("Remove…")
            .on_click(cx.listener(move |page, _, window, cx| {
                page.want_to_remove(removed.clone(), window, cx);
            }));
        h_flex().gap_2().child(test).child(change).child(remove)
    }
}

fn draw_tools(tools: &[OfferedTool], cx: &App) -> impl IntoElement {
    let lines = tools.iter().map(|tool| draw_tool(tool, cx));
    let lines: Vec<_> = lines.collect();
    v_flex()
        .gap_1()
        .child(heading("Tools for the agent", cx))
        .children(lines)
}

fn draw_tool(tool: &OfferedTool, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    // Only the first line, because some servers write a page about each.
    let about = tool.about.lines().next().unwrap_or_default().to_owned();
    let (kind, tag) = if tool.only_reads {
        ("Reads", Tag::secondary())
    } else {
        ("Can change something", Tag::warning())
    };
    h_flex()
        .py_1()
        .gap_4()
        .justify_between()
        .border_b_1()
        .border_color(theme.border)
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .child(div().truncate().text_sm().child(tool.name.clone()))
                .child(
                    div()
                        .truncate()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child(about),
                ),
        )
        .child(tag.outline().small().child(kind))
}
