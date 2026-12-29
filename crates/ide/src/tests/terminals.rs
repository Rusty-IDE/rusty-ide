//! Terminals in the window, with a real shell.

use std::{fs, path::Path, thread::sleep, time::Duration};

use gpui_kit::{
    point, px, test::TestWindowExt as _, AnyWindowHandle, Modifiers, MouseButton, MouseDownEvent,
    Pixels, Point, TestAppContext, VisualTestContext,
};

use crate::tabs::terminal::letter_size;

use super::{
    click,
    made_up::{bench, open, settle},
    open_tabs,
};

fn press(keys: &str, window: AnyWindowHandle, cx: &mut TestAppContext) {
    cx.simulate_keystrokes(window, keys);
    settle(cx);
}

fn is_shown(window: AnyWindowHandle, cx: &mut TestAppContext) -> bool {
    let found = window.update(cx, |_, window, _| window.try_find("terminal").is_some());
    found.unwrap()
}

/// The shell is a real program, so it is waited for in real time.
fn wait(cx: &TestAppContext, is_done: impl Fn() -> bool) {
    let waits = (0..1000).any(|_| {
        sleep(Duration::from_millis(10));
        settle(cx);
        is_done()
    });
    assert!(waits, "it took too long");
}

#[gpui_kit::test]
fn a_terminal_is_typed_in_hidden_and_closed(cx: &mut TestAppContext) {
    let bench = bench();
    let written = bench.folder.path().join("written");
    let window = open(bench.app, cx);
    press("ctrl-`", window, cx);
    assert!(is_shown(window, cx));
    cx.simulate_input(window, "echo $((40+2)) > written");
    press("enter", window, cx);
    wait(cx, || {
        fs::read_to_string(&written).is_ok_and(|text| text == "42\n")
    });

    press("ctrl-`", window, cx);
    assert!(!is_shown(window, cx));
    // It is the same one, and still runs.
    click("Terminals", window, cx);
    assert!(is_shown(window, cx));
    // A copy for the clipboard is no letter for the shell, and `ctrl` belongs to it.
    press("ctrl-c", window, cx);
    cx.simulate_input(window, "rm written");
    press("enter", window, cx);
    wait(cx, || !written.exists());

    press("secondary-w", window, cx);
    assert!(is_shown(window, cx), "a program runs, so the user is asked");
    click("ok", window, cx);
    assert!(!is_shown(window, cx));
    assert_eq!(open_tabs(window, cx), [2], "the chat is still open");
}

#[gpui_kit::test]
fn a_terminal_goes_when_its_shell_ends(cx: &mut TestAppContext) {
    let window = open(bench().app, cx);
    click("Terminals", window, cx);
    // The shell passes on the code of the last command.
    cx.simulate_input(window, "exit 130");
    press("enter", window, cx);
    let gone = (0..1000).any(|_| {
        sleep(Duration::from_millis(10));
        settle(cx);
        !is_shown(window, cx)
    });
    assert!(gone);
}

/// Runs a command that clears the screen and writes `done` when it is over.
fn run(command: &str, folder: &Path, window: AnyWindowHandle, cx: &mut TestAppContext) {
    cx.simulate_input(window, &format!("clear; {command}; echo > done"));
    press("enter", window, cx);
    wait(cx, || folder.join("done").exists());
}

/// The middle of a letter in the first line.
fn letter(column: usize, window: AnyWindowHandle, cx: &mut TestAppContext) -> Point<Pixels> {
    let place = window.update(cx, |_, window, cx| {
        window.find("terminal").bounds().origin
            + point(
                letter_size(window, cx).width * (column as f32 + 0.5),
                px(5.),
            )
    });
    place.unwrap()
}

#[gpui_kit::test]
fn a_place_in_a_file_opens_and_text_is_copied(cx: &mut TestAppContext) {
    let bench = bench();
    let folder = bench.folder.path();
    let window = open(bench.app, cx);
    fs::write(folder.join("a.rs"), "one\ntwo\n").unwrap();
    click("Terminals", window, cx);
    run("echo a.rs:2 word", folder, window, cx);

    let word = letter(8, window, cx);
    let mut visual = VisualTestContext::from_window(window, cx);
    visual.simulate_event(MouseDownEvent {
        position: word,
        button: MouseButton::Left,
        click_count: 2,
        ..MouseDownEvent::default()
    });
    press("cmd-c", window, cx);
    let copied = cx.read_from_clipboard().and_then(|item| item.text());
    assert_eq!(copied.as_deref(), Some("word"));

    let place = letter(2, window, cx);
    let secondary = cx.update(|cx| Modifiers::secondary_key(cx));
    VisualTestContext::from_window(window, cx).simulate_click(place, secondary);
    settle(cx);
    assert_eq!(
        open_tabs(window, cx).len(),
        3,
        "the chat, the terminal and the file"
    );
    cx.simulate_input(window, "x");
    press("secondary-s", window, cx);
    let text = fs::read_to_string(folder.join("a.rs")).unwrap();
    assert_eq!(text, "one\nxtwo\n");
}
