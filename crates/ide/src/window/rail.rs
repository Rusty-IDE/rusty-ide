//! Draws the narrow bar on the left. The upper buttons show a panel or hide it, and the lower ones open a tab.

use gpui_kit::{
    component::{tooltip::Tooltip, v_flex, ActiveTheme as _, Icon, IconName},
    prelude::FluentBuilder,
    TestSupportExt as _, *,
};

use crate::tabs::What;

use super::MainWindow;

impl MainWindow {
    pub(super) fn draw_rail(&self, cx: &mut Context<Self>) -> impl IntoElement {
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
        let panels: Vec<_> = panels.collect();
        let opens = |what: What, name, icon| {
            let open = cx.listener(move |main, _, window, cx| main.open(what.clone(), window, cx));
            draw_button(name, Icon::new(icon), cx).on_click(open)
        };
        let projects = opens(What::Projects, "Projects", IconName::FolderOpen);
        let settings = opens(What::Settings, "Settings", IconName::Settings);
        v_flex()
            .w(rems(3.))
            .flex_none()
            .items_center()
            .py_2()
            .gap_2()
            .bg(cx.theme().status_bar)
            .border_r_1()
            .border_color(cx.theme().border)
            .children(panels)
            .child(div().flex_1())
            .child(projects)
            .child(settings)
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
