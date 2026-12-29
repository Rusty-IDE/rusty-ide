//! The integrations.

use gpui_kit::TestAppContext;
use rusty_app::saved::Saved as _;

use super::{
    click, is_there,
    made_up::{bench, open, settle},
};

#[gpui_kit::test]
fn the_user_signs_in_picks_a_model_and_signs_out(cx: &mut TestAppContext) {
    let bench = bench();
    let window = open(bench.app, cx);
    click("model", window, cx);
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
    click("use-model", window, cx);
    assert_eq!(bench.settings.now().model.unwrap().name, "small");

    click("model", window, cx);
    click("sign-out", window, cx);
    assert!(!is_there("sign-out", window, cx));
}

#[gpui_kit::test]
fn the_user_connects_a_server_changes_and_removes_it(cx: &mut TestAppContext) {
    let bench = bench();
    let servers = || bench.settings.now().providers.own_servers;
    let window = open(bench.app, cx);
    click("Integrations", window, cx);
    click("connect-server", window, cx);
    click("save-server", window, cx);
    assert!(servers().is_empty(), "it has no name yet");
    click("server-label", window, cx);
    cx.simulate_input(window, "At home");
    click("save-server", window, cx);
    assert_eq!(servers()[0].label, "At home");
    assert!(!is_there("save-server", window, cx));

    // The page shows the new one now.
    click("change-server", window, cx);
    click("needs-key", window, cx);
    click("save-server", window, cx);
    assert!(servers()[0].needs_key);
    assert_eq!(servers().len(), 1);

    click("remove-server", window, cx);
    click("ok", window, cx);
    settle(cx);
    assert!(servers().is_empty());
    assert!(!is_there("change-server", window, cx));
}
