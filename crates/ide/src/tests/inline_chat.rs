//! The chat inside a file.

use std::{fs, sync::Arc};

use gpui_kit::{test::TestWindowExt as _, AnyWindowHandle, SharedString, TestAppContext};
use rusty_app::{
    chats::Spot,
    files::{Changed, Documents},
    state::SharedState,
};
use tempfile::TempDir;

use super::{
    choose_a_model, click, is_there,
    made_up::{bench, open, settle},
    made_up_project::Notebook,
    open_tabs, write,
};

const ASK: &str = "secondary-enter";

fn press(keys: &str, window: AnyWindowHandle, cx: &mut TestAppContext) {
    cx.simulate_keystrokes(window, keys);
    settle(cx);
}

struct Opened {
    window: AnyWindowHandle,
    said: Arc<Notebook>,
    documents: Documents,
    state: SharedState,
    folder: TempDir,
}

/// Opens a file with these lines. Its tab has the number 3.
fn open_file(text: &str, cx: &mut TestAppContext) -> Opened {
    let bench = bench();
    choose_a_model(&bench.settings);
    let file = bench.folder.path().join("a.rs");
    fs::write(&file, text).unwrap();
    let opened = Opened {
        documents: bench.app.documents.clone(),
        state: bench.app.state.clone(),
        window: open(bench.app, cx),
        said: bench.said,
        folder: bench.folder,
    };
    let line: SharedString = file.display().to_string().into();
    click(line, opened.window, cx);
    opened
}

impl Opened {
    fn last_spot(&self) -> Spot {
        let spots = self.said.5.lock().unwrap();
        spots.last().unwrap().clone().expect("it is in a file")
    }
}

#[gpui_kit::test]
fn the_agent_gets_the_lines_also_after_they_moved(cx: &mut TestAppContext) {
    let opened = open_file("one\ntwo\nthree\nfour\n", cx);
    let window = opened.window;
    press("down shift-down shift-down", window, cx);
    press(ASK, window, cx);
    write(window, cx);
    let expected = Spot {
        file: "a.rs".into(),
        lines: 2..=3,
        text: "two\nthree".into(),
    };
    assert_eq!(opened.last_spot(), expected);

    let file = opened.folder.path().join("a.rs");
    fs::write(file, "new\none\ntwo\nthree\nfour\n").unwrap();
    opened.documents.look(&Changed::Anything);
    settle(cx);
    write(window, cx);
    let moved = Spot {
        lines: 3..=4,
        ..expected
    };
    assert_eq!(opened.last_spot(), moved);
}

#[gpui_kit::test]
fn only_its_button_closes_the_chat(cx: &mut TestAppContext) {
    let opened = open_file("one\ntwo\n", cx);
    let window = opened.window;
    press(ASK, window, cx);
    assert!(!is_there("skill", window, cx));
    write(window, cx);
    cx.simulate_input(window, "half a mess");
    // Escape goes back to the code, and the same key to the chat.
    press("escape", window, cx);
    assert!(is_there("close-inline-chat", window, cx));
    press(ASK, window, cx);
    cx.simulate_input(window, "age");

    click("Settings", window, cx);
    assert!(!is_there("close-inline-chat", window, cx));
    press("secondary-w", window, cx);
    assert!(is_there("close-inline-chat", window, cx));
    press(ASK, window, cx);
    press("enter", window, cx);
    let said = opened.said.0.lock().unwrap().clone();
    assert_eq!(said, ["hello to Large", "half a message to Large"]);

    // The agent works, so the user is asked first.
    click("close-inline-chat", window, cx);
    assert!(is_there("close-inline-chat", window, cx));
    click("ok", window, cx);
    assert!(!is_there("close-inline-chat", window, cx));
    assert!(opened.state.now().inline_chats.is_empty());
}

#[gpui_kit::test]
fn a_file_with_a_working_chat_asks_before_it_closes(cx: &mut TestAppContext) {
    let opened = open_file("one\n", cx);
    let window = opened.window;
    press(ASK, window, cx);
    write(window, cx);
    click(("close-tab", 3_usize), window, cx);
    assert_eq!(open_tabs(window, cx), [2, 3]);
    click("ok", window, cx);
    assert_eq!(open_tabs(window, cx), [2]);
    assert!(opened.state.now().inline_chats.is_empty());
}

#[gpui_kit::test]
fn the_chat_is_below_its_lines(cx: &mut TestAppContext) {
    let window = open_file("one\ntwo\nthree\n", cx).window;
    let top = |cx: &mut TestAppContext| {
        let top = window.update(cx, |_, window, _| {
            window.find("close-inline-chat").bounds().top()
        });
        top.unwrap()
    };
    press(ASK, window, cx);
    let first = top(cx);
    // Nothing was said yet, so it comes along.
    press("escape down down", window, cx);
    press(ASK, window, cx);
    assert!(top(cx) > first);
}
