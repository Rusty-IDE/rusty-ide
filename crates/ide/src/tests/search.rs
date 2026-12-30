//! Finding a text in a chat.

use gpui_kit::{test::TestWindowExt as _, AnyWindowHandle, TestAppContext};

use super::{
    choose_a_model, click, is_there,
    made_up::{bench, open, settle},
};

fn say(text: &str, window: AnyWindowHandle, cx: &mut TestAppContext) {
    cx.simulate_input(window, text);
    cx.simulate_keystrokes(window, "enter");
    settle(cx);
}

fn matches(window: AnyWindowHandle, cx: &mut TestAppContext) -> String {
    let label = window.update(cx, |_, window, _| {
        window.find("matches").label().map(ToString::to_string)
    });
    label.unwrap().unwrap_or_default()
}

#[gpui_kit::test]
fn the_user_goes_from_match_to_match(cx: &mut TestAppContext) {
    let bench = bench();
    choose_a_model(&bench.settings);
    let window = open(bench.app, cx);
    for text in ["the first apple", "a pear", "an Apple again"] {
        say(text, window, cx);
    }
    cx.simulate_keystrokes(window, "secondary-f");
    settle(cx);
    cx.simulate_input(window, "apple");
    settle(cx);
    assert!(matches(window, cx).ends_with(" of 2"));
    let before = matches(window, cx);
    click("match-after", window, cx);
    assert_ne!(matches(window, cx), before);
    cx.simulate_keystrokes(window, "enter");
    settle(cx);
    assert_eq!(matches(window, cx), before, "it goes around");
    cx.simulate_input(window, "s");
    settle(cx);
    assert_eq!(matches(window, cx), "Not found");
    cx.simulate_keystrokes(window, "escape");
    settle(cx);
    assert!(!is_there("matches", window, cx));
    // The user can write again at once.
    say("more", window, cx);
    assert_eq!(bench.said.0.lock().unwrap().len(), 4);
}
