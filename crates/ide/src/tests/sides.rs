//! Two tabs beside each other.

use std::sync::Arc;

use gpui_kit::{test::TestWindowExt as _, AnyWindowHandle, TestAppContext};
use rusty_app::changes::{ChangedFile, OpenChanges, Stage};

use super::{
    choose_a_model, click, is_there,
    made_up::{bench, open, settle},
    open_tabs, write,
};

const OTHER_SIDE: &str = "secondary-\\";

fn press(keys: &str, window: AnyWindowHandle, cx: &mut TestAppContext) {
    cx.simulate_keystrokes(window, keys);
    settle(cx);
}

#[gpui_kit::test]
fn a_chat_that_works_moves_and_goes_on(cx: &mut TestAppContext) {
    let bench = bench();
    choose_a_model(&bench.settings);
    let window = open(bench.app, cx);
    write(window, cx);
    press(OTHER_SIDE, window, cx);
    assert_eq!(open_tabs(window, cx), [2], "the only tab stays");

    click("Settings", window, cx);
    click(("close-tab", 2_usize), window, cx);
    click("cancel", window, cx);
    press(OTHER_SIDE, window, cx);
    // It is the first one there. The chat is still on the left.
    assert_eq!(open_tabs(window, cx), [1, 2]);
    press("secondary-alt-\\", window, cx);
    press(OTHER_SIDE, window, cx);
    // Both are on the right now, and the chat still asks before it is closed.
    assert_eq!(open_tabs(window, cx), [1, 2]);
    press("secondary-w", window, cx);
    assert_eq!(open_tabs(window, cx), [1, 2]);
    click("ok", window, cx);
    assert_eq!(open_tabs(window, cx), [1]);
}

#[gpui_kit::test]
fn a_thing_that_is_open_on_the_other_side_is_shown_there(cx: &mut TestAppContext) {
    let window = open(bench().app, cx);
    click("Settings", window, cx);
    press(OTHER_SIDE, window, cx);
    press("secondary-alt-\\", window, cx);
    click("Settings", window, cx);
    assert_eq!(open_tabs(window, cx), [1, 2]);
    // The side with the settings is the one in use now.
    click("Integrations", window, cx);
    press("secondary-w", window, cx);
    press("secondary-w", window, cx);
    assert_eq!(open_tabs(window, cx), [2]);
    // The chat has the keys again, and is the one that closes.
    press("secondary-w", window, cx);
    assert!(open_tabs(window, cx).is_empty());
    assert!(!is_there("terminal", window, cx));
}

#[gpui_kit::test]
fn the_changes_of_a_chat_open_beside_it(cx: &mut TestAppContext) {
    let bench = bench();
    choose_a_model(&bench.settings);
    let state = bench.app.state.clone();
    let window = open(bench.app, cx);
    write(window, cx);
    click("Settings", window, cx);
    press(OTHER_SIDE, window, cx);
    let chat = bench.said.1.lock().unwrap().unwrap();
    let file = ChangedFile {
        path: "a".into(),
        patch: "--- a/a\n+++ b/a\n@@ -1 +1 @@\n-old\n+new\n".into(),
        changed_by_others: false,
    };
    let changes = Arc::new(OpenChanges {
        files: vec![file],
        may_be_more: false,
        stage: Stage::Finished,
    });
    state.change(|state| {
        state.changes.insert(chat, changes);
    });
    settle(cx);
    click("show-changes", window, cx);
    // It is the second one there, after the settings.
    let is_right = window.update(cx, |_, window, _| {
        let right = window.within("right-side");
        right.try_find(("close-tab", 2_usize)).is_some()
    });
    assert!(is_right.unwrap());
    assert!(is_there("show-changes", window, cx), "the chat is visible");
}
