//! The integrations.

use gpui_kit::{px, size, AnyWindowHandle, ElementId, TestAppContext};
use rusty_app::{models::KeyWish, saved::Saved as _};

use super::{
    click, is_there,
    made_up::{bench, open, settle},
    models::pick_model,
};

#[gpui_kit::test]
fn the_user_signs_in_picks_a_model_and_signs_out(cx: &mut TestAppContext) {
    let bench = bench();
    let window = open(bench.app, cx);
    // Without an account, the list of models leads to the page where the user signs in.
    pick_model("made", window, cx);
    click("sign-in", window, cx);
    assert!(
        !is_there("open-page", window, cx),
        "the user is asked first"
    );
    click("ok", window, cx);
    assert!(is_there("open-page", window, cx));
    bench.provider.entered.notify_one();
    settle(cx);
    assert!(!is_there("open-page", window, cx));
    pick_model("small", window, cx);
    assert_eq!(bench.settings.now().model.unwrap().label(), "Small");

    click("sign-out", window, cx);
    assert!(!is_there("sign-out", window, cx));
}

#[gpui_kit::test]
fn the_user_adds_a_provider_with_a_key_changes_and_removes_it(cx: &mut TestAppContext) {
    let bench = bench();
    let servers = || bench.settings.now().providers.own_servers;
    let kept = || bench.provider.kept.lock().unwrap().pop().unwrap().1;
    let window = open(bench.app, cx);
    // All fields are seen at once.
    cx.simulate_window_resize(window, size(px(1200.), px(1400.)));
    click("Integrations", window, cx);
    click("connect-server", window, cx);
    click("save-server", window, cx);
    assert!(servers().is_empty(), "it has no name yet");
    fill("server-label", "Fast", window, cx);
    fill(
        "server-address",
        "https://fast.example/v1/chat/completions",
        window,
        cx,
    );
    fill("server-key", "secret", window, cx);
    click("save-server", window, cx);
    let server = &servers()[0];
    assert_eq!(server.address, "https://fast.example/v1");
    assert!(server.needs_key);
    assert!(kept().key == KeyWish::Replace("secret".into()));
    assert!(!is_there("save-server", window, cx));

    // The page shows the new one now. Its key stays when no other is entered.
    click("change-server", window, cx);
    click("more-settings", window, cx);
    click("add-line", window, cx);
    fill(("line-name", 0_usize), "x-org", window, cx);
    fill(("line-value", 0_usize), "mine", window, cx);
    click("save-server", window, cx);
    assert_eq!(servers()[0].headers, ["x-org"]);
    assert_eq!(servers().len(), 1);
    let secrets = kept();
    assert!(secrets.key == KeyWish::Keep);
    assert_eq!(secrets.headers, [("x-org".into(), "mine".into())]);

    click("remove-server", window, cx);
    click("ok", window, cx);
    settle(cx);
    assert!(servers().is_empty());
    assert_eq!(kept().dropped_headers, ["x-org"]);
    assert!(!is_there("change-server", window, cx));
}

pub fn fill(
    field: impl Into<ElementId>,
    text: &str,
    window: AnyWindowHandle,
    cx: &mut TestAppContext,
) {
    click(field, window, cx);
    cx.simulate_input(window, text);
}
