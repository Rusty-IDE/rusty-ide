//! The page with the MCP servers.

use gpui_kit::{px, size, TestAppContext};
use rusty_app::mcp::Reach;

use super::{
    click,
    integrations::fill,
    is_there,
    made_up::{bench, open, settle},
};

#[gpui_kit::test]
fn the_user_adds_a_server_turns_it_off_and_removes_it(cx: &mut TestAppContext) {
    let bench = bench();
    let servers = bench.servers.clone();
    let window = open(bench.app, cx);
    // All fields are seen at once.
    cx.simulate_window_resize(window, size(px(1200.), px(1400.)));
    click("MCP servers", window, cx);
    assert!(!is_there("mcp-on", window, cx));
    click("add-mcp-server", window, cx);
    click("save-mcp-server", window, cx);
    assert!(servers.all.lock().unwrap().is_empty(), "it needs a token");
    fill("mcp-token", "t-1", window, cx);
    click("save-mcp-server", window, cx);
    assert!(!is_there("save-mcp-server", window, cx));
    let github = servers.all.lock().unwrap()[0].clone();
    assert_eq!((&*github.name, github.is_on), ("github", true));
    assert!(matches!(github.reach, Reach::Address(_)));
    let secret = ("Authorization".to_owned(), "Bearer t-1".to_owned());
    assert_eq!(servers.kept.lock().unwrap()[0], [secret]);

    // Its name is taken now.
    click("add-mcp-server", window, cx);
    fill("mcp-token", "t-2", window, cx);
    click("save-mcp-server", window, cx);
    assert!(is_there("save-mcp-server", window, cx));
    fill("mcp-name", "-2", window, cx);
    click("save-mcp-server", window, cx);
    assert_eq!(servers.all.lock().unwrap()[1].name, "github-2");

    // The page shows the new one. Changing one does not turn it on.
    click("mcp-on", window, cx);
    assert!(!servers.all.lock().unwrap()[1].is_on);
    click("change-mcp-server", window, cx);
    assert!(!is_there("mcp-name", window, cx));
    fill("mcp-token", "t-3", window, cx);
    click("save-mcp-server", window, cx);
    let changed = servers.all.lock().unwrap()[1].clone();
    assert_eq!((&*changed.name, changed.is_on), ("github-2", false));

    click("mcp-github", window, cx);
    click("remove-mcp-server", window, cx);
    click("ok", window, cx);
    settle(cx);
    let left = servers.all.lock().unwrap().clone();
    assert_eq!(left, [changed]);
}
