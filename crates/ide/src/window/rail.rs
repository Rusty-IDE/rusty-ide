//! Draws the narrow bar on the left with a button for each page.

use gpui_kit::{
    component::{tooltip::Tooltip, v_flex, ActiveTheme as _, Icon, IconName},
    prelude::FluentBuilder as _,
    *,
};

use super::{MainWindow, Page};

impl MainWindow {
    pub(super) fn draw_rail(&self, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .w(rems(3.))
            .flex_none()
            .items_center()
            .py_2()
            .gap_2()
            .bg(cx.theme().status_bar)
            .border_r_1()
            .border_color(cx.theme().border)
            .child(self.draw_button(Page::Start, "Open folder", IconName::FolderOpen, cx))
            .child(self.draw_button(Page::Project, "Agent", IconName::Bot, cx))
            .child(div().flex_1())
            .child(self.draw_button(Page::Settings, "Settings", IconName::Settings, cx))
    }

    fn draw_button(
        &self,
        page: Page,
        label: &'static str,
        icon: IconName,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let is_shown = self.page == page;
        let theme = cx.theme();
        let (hover, selected, primary) = (theme.accent, theme.sidebar_accent, theme.primary);
        div()
            .id(label)
            .role(Role::Button)
            .aria_label(label)
            .aria_selected(is_shown)
            .tab_index(0)
            .p_2()
            .rounded(theme.radius)
            .cursor_pointer()
            .text_color(theme.muted_foreground)
            .hover(|button| button.bg(hover))
            .when(is_shown, |button| button.bg(selected).text_color(primary))
            .tooltip(move |window, cx| Tooltip::new(label).build(window, cx))
            .on_click(cx.listener(move |main, _, _, cx| main.show(page, cx)))
            .child(Icon::new(icon))
    }
}
