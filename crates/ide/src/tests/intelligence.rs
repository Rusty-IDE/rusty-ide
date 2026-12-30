//! The settings for small and special models.

use super::{
    click,
    made_up::{bench, open, settle},
};
use gpui_kit::{px, size, test::TestWindowExt as _, TestAppContext};

#[gpui_kit::test]
fn the_user_saves_and_removes_a_key_for_searching_the_web(cx: &mut TestAppContext) {
    let bench = bench();
    bench.provider.know_the_user();
    let window = open(bench.app, cx);
    cx.simulate_window_resize(window, size(px(1200.), px(1800.)));
    click("Settings", window, cx);
    let page = window.update(cx, |_, window, cx| {
        window.within("0-2").click("sidebar-item", cx);
    });
    page.unwrap();
    settle(cx);
    click(("save-search-key", 0_usize), window, cx);
    assert_eq!(
        *bench.provider.search_key.0.lock().unwrap(),
        None,
        "nothing was entered"
    );
    click(("search-key", 0_usize), window, cx);
    cx.simulate_input(window, "mine");
    click(("save-search-key", 0_usize), window, cx);
    assert_eq!(
        bench.provider.search_key.0.lock().unwrap().as_deref(),
        Some("mine")
    );
    click(("forget-search-key", 0_usize), window, cx);
    assert_eq!(*bench.provider.search_key.0.lock().unwrap(), None);
}
