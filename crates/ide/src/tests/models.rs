//! The list of models, and what is left of a subscription.

use gpui_kit::{test::TestWindowExt as _, AnyWindowHandle, TestAppContext};
use rusty_app::saved::Saved as _;

use super::{
    choose_a_model, click, is_there,
    made_up::{bench, open, settle},
    write,
};

/// Opens the list, searches in it, and takes what is found first.
pub fn pick_model(search: &str, window: AnyWindowHandle, cx: &mut TestAppContext) {
    click("model", window, cx);
    cx.simulate_input(window, search);
    settle(cx);
    let pressed = window.update(cx, |_, window, cx| window.press("enter", cx));
    pressed.unwrap();
    settle(cx);
}

#[gpui_kit::test]
fn a_chat_has_its_own_model(cx: &mut TestAppContext) {
    let bench = bench();
    choose_a_model(&bench.settings);
    bench.provider.know_the_user();
    let window = open(bench.app, cx);
    pick_model("small", window, cx);
    write(window, cx);
    assert_eq!(*bench.said.0.lock().unwrap(), ["hello to Small"]);
    let usual = || bench.settings.now().model.unwrap();
    assert_eq!(usual().label(), "Large");
}

#[gpui_kit::test]
fn the_title_bar_tells_what_is_left(cx: &mut TestAppContext) {
    let bench = bench();
    bench.provider.know_the_user();
    let window = open(bench.app, cx);
    click("usage", window, cx);
    let shows = |id, cx: &mut TestAppContext| is_there(id, window, cx);
    assert!(shows("ask-usage-again", cx));
    let limit = window.update(cx, |_, window, _| {
        window.try_find(("left", 0_usize)).is_some()
    });
    assert!(limit.unwrap());
}

#[gpui_kit::test]
fn nothing_is_told_about_usage_without_an_account(cx: &mut TestAppContext) {
    let window = open(bench().app, cx);
    assert!(!is_there("usage", window, cx));
}
