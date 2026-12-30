//! Draws the narrow bar on the left. The upper buttons show a panel or hide it, and the lower ones open the terminals or a tab.

use gpui_kit::{
    component::{tooltip::Tooltip, v_flex, ActiveTheme as _, Icon, IconName},
    prelude::FluentBuilder,
    TestSupportExt as _, *,
};

use crate::{
    tabs::{library::Kind, What},
    theme,
};

use super::MainWindow;

impl MainWindow {
    pub(super) fn draw_rail(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let opens = |what: What, name, icon: Icon| {
            let open = cx.listener(move |main, _, window, cx| main.open(what.clone(), window, cx));
            draw_button(name, icon, cx).on_click(open)
        };
        let has_project = self.open.is_some();
        let library = has_project.then(|| {
            let (skills, workflows) = (theme::skills_icon(), theme::workflows_icon());
            let skills = opens(What::Library(Kind::Skills), "Skills", skills);
            let workflows = opens(What::Library(Kind::Workflows), "Workflows", workflows);
            let health = opens(What::CodeHealth, "Code Health", theme::health_icon());
            let specs = opens(What::Specs, "Specs", theme::specs_icon());
            let runs = opens(What::Runs, "Runs", theme::runs_icon());
            let servers = opens(What::McpServers, "MCP servers", theme::mcp_icon());
            [runs, health, specs, skills, workflows, servers]
        });
        let integrations = theme::integrations_icon();
        let integrations = opens(What::Integrations, "Integrations", integrations);
        let projects = opens(What::Projects, "Projects", IconName::FolderOpen.into());
        let settings = opens(What::Settings, "Settings", IconName::Settings.into());
        let is_shown = self.bottom.is_open(cx);
        let terminals = draw_button("Terminals", theme::terminal_icon(), cx)
            .aria_selected(is_shown)
            .when(is_shown, |button| button.text_color(cx.theme().primary))
            .on_click(cx.listener(|main, _, window, cx| main.toggle_terminals(window, cx)));
        v_flex()
            .w(rems(3.))
            .flex_none()
            .items_center()
            .py_2()
            .gap_2()
            .bg(cx.theme().status_bar)
            .border_r_1()
            .border_color(cx.theme().border)
            .children(self.draw_panel_buttons(cx))
            .child(div().flex_1())
            .children(library.into_iter().flatten())
            .child(terminals)
            .child(integrations)
            .child(projects)
            .child(settings)
    }

    fn draw_panel_buttons(&self, cx: &Context<Self>) -> Vec<impl IntoElement + use<>> {
        let panels = self.sidebar.read(cx).buttons(cx).into_iter().enumerate();
        let panels = panels.map(|(place, (name, icon, is_shown))| {
            let toggle = cx.listener(move |main, _, _, cx| {
                main.sidebar
                    .update(cx, |sidebar, cx| sidebar.toggle(place, cx));
            });
            draw_button(name, icon, cx)
                .aria_selected(is_shown)
                .when(is_shown, |button| {
                    button
                        .bg(cx.theme().sidebar_accent)
                        .text_color(cx.theme().primary)
                })
                .on_click(toggle)
        });
        panels.collect()
    }
}

fn draw_button(
    label: &'static str,
    icon: Icon,
    cx: &App,
) -> impl StatefulInteractiveElement + Styled + FluentBuilder + IntoElement + use<> {
    let theme = cx.theme();
    let hover = theme.accent;
    div()
        .id(label)
        .test_support()
        .role(Role::Button)
        .aria_label(label)
        .tab_index(0)
        .p_2()
        .rounded(theme.radius)
        .cursor_pointer()
        .text_color(theme.muted_foreground)
        .hover(|button| button.bg(hover))
        .tooltip(move |window, cx| Tooltip::new(label).build(window, cx))
        .child(icon)
}
