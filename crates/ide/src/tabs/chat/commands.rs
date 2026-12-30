//! Draws what the user can type after a "/".

use gpui_kit::{
    component::{h_flex, input::Position, v_flex, ActiveTheme as _},
    TestSupportExt as _, *,
};
use rusty_app::chats::{commands_for, Command};

use super::Chat;

impl Chat {
    /// Only while the text can still become one.
    pub(super) fn draw_commands(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let commands = commands_for(&self.text.read(cx).value());
        if commands.is_empty() || self.spot.is_some() {
            return None;
        }
        let commands: Vec<_> = commands
            .into_iter()
            .map(|command| draw_command(command, cx))
            .collect();
        Some(
            v_flex()
                .w_full()
                .p_1()
                .bg(cx.theme().popover)
                .border_1()
                .border_color(cx.theme().border)
                .rounded(cx.theme().radius_lg)
                .children(commands),
        )
    }

    /// Completes the command. What has to follow is up to the user.
    fn take(&self, command: Command, window: &mut Window, cx: &mut Context<Self>) {
        self.text.update(cx, |text, cx| {
            let start = format!("{} ", command.name);
            let end = Position::new(0, start.len() as u32);
            text.set_value(start, window, cx);
            text.set_cursor_position(end, window, cx);
            text.focus(window, cx);
        });
        cx.notify();
    }
}

fn draw_command(command: Command, cx: &mut Context<Chat>) -> impl IntoElement + use<> {
    let take = cx.listener(move |chat, _: &ClickEvent, window, cx| chat.take(command, window, cx));
    let muted = cx.theme().muted_foreground;
    h_flex()
        .id(command.name)
        .test_support()
        .role(Role::Button)
        .aria_label(command.name)
        .px_2()
        .py_1()
        .gap_2()
        .rounded(cx.theme().radius)
        .cursor_pointer()
        .hover(|line| line.bg(cx.theme().accent))
        .on_click(take)
        .child(command.name)
        .child(div().text_color(muted).child(command.then))
        .child(div().flex_1())
        .child(div().text_sm().text_color(muted).child(command.about))
}
