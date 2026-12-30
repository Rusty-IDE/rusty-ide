//! What the user sees of a new version.

use gpui_kit::{test::TestWindowExt as _, TestAppContext};
use rusty_app::updates::{Stage, Update};

use super::{
    choose_a_model, click, is_there,
    made_up::{bench, open, settle},
    write,
};

fn update(stage: Stage) -> Option<Update> {
    let mut update = Update::made_up("9.0.0", "It is faster.");
    update.stage = stage;
    Some(update)
}

#[gpui_kit::test]
fn a_new_version_is_offered_until_the_user_puts_it_away(cx: &mut TestAppContext) {
    let bench = bench();
    let state = bench.app.state.clone();
    let window = open(bench.app, cx);
    assert!(!is_there("update-now", window, cx));
    state.change(|state| state.update = update(Stage::Offered));
    settle(cx);
    assert!(is_there("update-now", window, cx));
    click("update-later", window, cx);
    assert!(!is_there("update-now", window, cx));
}

#[gpui_kit::test]
fn an_agent_that_works_is_not_stopped_without_asking(cx: &mut TestAppContext) {
    let bench = bench();
    choose_a_model(&bench.settings);
    let state = bench.app.state.clone();
    let window = open(bench.app, cx);
    write(window, cx);
    state.change(|state| {
        state.update = update(Stage::Ready);
        state.restart_to_update = true;
    });
    settle(cx);
    assert!(!state.now().restart_to_update);
    // The made-up app has one problem from the start.
    let second = ("problem", 1_usize);
    assert!(!is_there(second, window, cx));
    click("ok", window, cx);
    assert!(is_there(second, window, cx), "it says why it did not work");
}

#[gpui_kit::test]
fn the_settings_say_why_a_build_at_home_does_not_look(cx: &mut TestAppContext) {
    let window = open(bench().app, cx);
    click("Settings", window, cx);
    let page = window.update(cx, |_, window, cx| {
        window.within("0-6").click("sidebar-item", cx);
    });
    page.unwrap();
    settle(cx);
    click("look-for-update", window, cx);
    assert!(is_there("look-for-update-result", window, cx));
}
