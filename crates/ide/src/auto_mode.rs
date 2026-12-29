//! Turns Auto mode on and off.

use gpui_kit::{
    component::{switch::Switch, WindowExt as _},
    *,
};

use crate::shared::Shared;

const WARNING: &str = "The agent then runs every command and changes files without asking you, in every chat. That includes \
    commands that delete or publish something. When it asks a question, the answer it recommends is taken.\n\n\
    A step of a workflow that says “ask me” still waits for you.";

/// Shows whether it is on. The user confirms turning it on.
pub fn switch(shared: &Shared, cx: &App) -> Switch {
    let is_on = shared.settings.read(cx).auto_mode;
    let shared = shared.clone();
    Switch::new("auto-mode")
        .checked(is_on)
        .on_click(move |on, window, cx| {
            if *on {
                confirm(shared.clone(), window, cx);
            } else {
                shared.change_settings(|settings| settings.auto_mode = false, cx);
            }
        })
}

fn confirm(shared: Shared, window: &mut Window, cx: &mut App) {
    window.open_alert_dialog(cx, move |dialog, _, _| {
        let shared = shared.clone();
        dialog
            .confirm()
            .title("Turn on Auto mode?")
            .description(WARNING)
            .ok_text("Turn on")
            .on_ok(move |_, _, cx| {
                shared.change_settings(|settings| settings.auto_mode = true, cx);
                true
            })
    });
}
