//! The Code Health tab, with a real analysis of made-up repositories.

use std::{fs, sync::Arc};

use gpui_kit::{test::TestWindowExt as _, AnyWindowHandle, TestAppContext};
use tempfile::TempDir;

use super::{
    choose_a_model, click, is_there,
    made_up::{bench, open, settle},
    made_up_project::Notebook,
    open_tabs,
};

const DEEP: &str = "function deep(a) {\n  if (a) { for (;;) { if (a > 1) { while (a) { if (a > 2) { if (a > 3) { return 1; } } } } } }\n  return 2;\n}\n";

struct Opened {
    window: AnyWindowHandle,
    said: Arc<Notebook>,
    folder: TempDir,
}

fn show_list(place: usize, window: AnyWindowHandle, cx: &mut TestAppContext) {
    let click = window.update(cx, |_, window, cx| {
        window.within("health-lists").click(place, cx);
    });
    click.unwrap();
    settle(cx);
}

/// The repository `one` with a bad file and a good one, and the tab in front.
fn open_health(cx: &mut TestAppContext) -> Opened {
    let bench = bench();
    let one = bench.folder.path().join("one");
    fs::write(one.join("bad.js"), DEEP).unwrap();
    fs::write(one.join("good.js"), "export const a = 1;\n").unwrap();
    fs::write(one.join("Dockerfile"), "FROM ubuntu\n").unwrap();
    choose_a_model(&bench.settings);
    let window = open(bench.app, cx);
    click("Code Health", window, cx);
    for _ in 0..50 {
        if is_there("file bad.js", window, cx) {
            break;
        }
        settle(cx);
    }
    Opened {
        window,
        said: bench.said,
        folder: bench.folder,
    }
}

#[gpui_kit::test]
fn the_user_finds_the_worst_file_and_lets_the_agent_improve_it(cx: &mut TestAppContext) {
    let Opened {
        window,
        said,
        folder: _folder,
    } = open_health(cx);
    assert!(is_there("file good.js", window, cx));
    click("file bad.js", window, cx);
    click("improve-file", window, cx);
    assert_eq!(open_tabs(window, cx), [2, 3, 4]);
    // Nothing is sent until the user wants it.
    assert!(said.0.lock().unwrap().is_empty());
    click("send", window, cx);
    let message = said.0.lock().unwrap().join("");
    assert!(
        message.starts_with("Improve the code in `one/bad.js`."),
        "{message}"
    );
    let wishes = said.2.lock().unwrap();
    assert_eq!(wishes[0].skill.as_deref(), Some("refactor"));
}

#[gpui_kit::test]
fn a_kind_of_issue_shows_its_files_until_it_is_taken_away(cx: &mut TestAppContext) {
    let Opened {
        window,
        folder: _folder,
        ..
    } = open_health(cx);
    show_list(1, window, cx);
    click("issue Nested complexity", window, cx);
    assert!(is_there("file bad.js", window, cx));
    assert!(!is_there("file good.js", window, cx));
    click("not-only-Nested complexity", window, cx);
    assert!(is_there("file good.js", window, cx));
}

#[gpui_kit::test]
fn infrastructure_can_be_shown_alone(cx: &mut TestAppContext) {
    let opened = open_health(cx);
    let window = opened.window;
    assert!(is_there("file Dockerfile", window, cx));
    click("only-infrastructure", window, cx);
    assert!(!is_there("file bad.js", window, cx));
    click("file Dockerfile", window, cx);
    click("improve-file", window, cx);
    click("send", window, cx);
    let message = opened.said.0.lock().unwrap().join("");
    assert!(
        message.starts_with("Improve `one/Dockerfile` (Docker)."),
        "{message}"
    );
    let wishes = opened.said.2.lock().unwrap();
    assert_eq!(wishes[0].skill.as_deref(), Some("infrastructure"));
}

#[gpui_kit::test]
fn a_line_opens_in_the_file(cx: &mut TestAppContext) {
    let Opened { window, folder, .. } = open_health(cx);
    click("file bad.js", window, cx);
    click("function 1: deep", window, cx);
    assert_eq!(open_tabs(window, cx), [2, 3, 4]);
    cx.simulate_input(window, "// ");
    cx.dispatch_action(window, crate::Save);
    settle(cx);
    let text = fs::read_to_string(folder.path().join("one/bad.js")).unwrap();
    assert!(text.starts_with("// function deep"), "{text}");
}

#[gpui_kit::test]
fn a_file_is_picked_on_the_map(cx: &mut TestAppContext) {
    let opened = open_health(cx);
    let window = opened.window;
    show_list(3, window, cx);
    assert!(is_there("map good.js", window, cx));
    click("map bad.js", window, cx);
    assert!(is_there("improve-file", window, cx));
    // The map stays, beside what is wrong with the file.
    assert!(is_there("map good.js", window, cx));
}

#[gpui_kit::test]
fn the_past_shows_what_got_worse(cx: &mut TestAppContext) {
    let opened = open_health(cx);
    let window = opened.window;
    show_list(4, window, cx);
    for _ in 0..50 {
        if is_there("moved bad.js", window, cx) {
            break;
        }
        settle(cx);
    }
    assert!(is_there("health-since", window, cx));
    click("moved bad.js", window, cx);
    assert!(is_there("improve-file", window, cx));
}
