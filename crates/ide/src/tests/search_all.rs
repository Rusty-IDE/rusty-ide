//! Finding files and lines in the whole project: with the search, and with an `@` in a chat.

use std::{fs, time::Duration};

use gpui_kit::{px, size, test::TestWindowExt as _, AnyWindowHandle, TestAppContext};

use super::{
    choose_a_model, click, is_there,
    made_up::{bench, open, settle, Bench},
    open_tabs,
};

fn project() -> Bench {
    let bench = bench();
    choose_a_model(&bench.settings);
    let folder = bench.folder.path();
    fs::create_dir_all(folder.join("shop/old")).unwrap();
    fs::write(
        folder.join("shop/price.rs"),
        "one\nlet Apple = 1;\napples\n",
    )
    .unwrap();
    fs::write(folder.join("shop/old/apple tree.txt"), "").unwrap();
    bench
}

fn keys(keys: &str, window: AnyWindowHandle, cx: &mut TestAppContext) {
    cx.simulate_keystrokes(window, keys);
    settle(cx);
}

fn write(text: &str, window: AnyWindowHandle, cx: &mut TestAppContext) {
    cx.simulate_input(window, text);
    // The search waits until the user rests.
    cx.executor().advance_clock(Duration::from_millis(200));
    settle(cx);
}

/// How many lines the list has.
fn found(window: AnyWindowHandle, cx: &mut TestAppContext) -> usize {
    let found = window.update(cx, |_, window, _| {
        let lines = (0..20_usize).filter(|line| window.try_find(("found", *line)).is_some());
        lines.count()
    });
    found.unwrap()
}

#[gpui_kit::test]
fn the_user_searches_all_files_and_goes_to_a_line(cx: &mut TestAppContext) {
    let bench = project();
    let state = bench.app.state.clone();
    let window = open(bench.app, cx);
    cx.simulate_window_resize(window, size(px(1200.), px(900.)));
    keys("secondary-shift-f", window, cx);
    write("apple", window, cx);
    // Two headings, two files and two lines.
    assert_eq!(found(window, cx), 6);
    click("search-case", window, cx);
    cx.executor().advance_clock(Duration::from_millis(200));
    settle(cx);
    assert_eq!(found(window, cx), 5, "only the line with `apples`");
    // It is shown again, and the text can be replaced.
    keys("secondary-shift-f", window, cx);
    write("Apple", window, cx);
    assert_eq!(found(window, cx), 3);

    assert_eq!(open_tabs(window, cx), [2]);
    keys("down down down", window, cx);
    keys("enter", window, cx);
    assert_eq!(open_tabs(window, cx), [2, 3]);
    assert_eq!(state.now().go_to, None, "the file went there");
    keys("secondary-shift-f", window, cx);
    write("nowhere", window, cx);
    assert_eq!(found(window, cx), 0);
}

#[gpui_kit::test]
fn an_at_sign_offers_files_and_folders(cx: &mut TestAppContext) {
    let bench = project();
    let said = bench.said.clone();
    let window = open(bench.app, cx);
    write("read @sho", window, cx);
    assert!(is_there(("mention", 0_usize), window, cx));
    // The folder comes first. Enter takes it, and does not send.
    keys("enter", window, cx);
    assert!(!is_there(("mention", 0_usize), window, cx));
    write("and @tree", window, cx);
    click(("mention", 0_usize), window, cx);
    write("and @price", window, cx);
    keys("escape", window, cx);
    assert!(!is_there(("mention", 0_usize), window, cx));
    write(".", window, cx);
    assert!(!is_there(("mention", 0_usize), window, cx), "it stays away");
    keys("enter", window, cx);
    let said = said.0.lock().unwrap();
    let expected = "read @shop and @\"shop/old/apple tree.txt\" and @price. to Large";
    assert_eq!(said[0], expected);
}
