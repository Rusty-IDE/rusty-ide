//! The window with a made-up app.

mod computer;
mod files;
mod made_up;
mod terminals;

use std::{sync::Arc, time::Duration};

use gpui_kit::{
    px, size, test::TestWindowExt as _, AnyWindowHandle, ElementId, SharedString, TestAppContext,
};
use rusty_app::{
    changes::{ChangedFile, OpenChanges},
    saved::{JsonFile, Saved as _},
    settings::{ChosenModel, Settings},
};

use self::made_up::{bench, open, settle};

fn choose_a_model(settings: &JsonFile<Settings>) {
    let model = ChosenModel {
        provider: "made-up".into(),
        name: "large".into(),
        label: "Large".into(),
    };
    let edit = |settings: &mut Settings| settings.model = Some(model);
    settings.change(Box::new(edit)).unwrap();
}

/// Writes a message, and sends it.
fn write(window: AnyWindowHandle, cx: &mut TestAppContext) {
    cx.simulate_input(window, "hello");
    let sent = window.update(cx, |_, window, cx| window.press("enter", cx));
    sent.unwrap();
    settle(cx);
}

#[gpui_kit::test]
fn a_message_goes_to_the_chosen_model(cx: &mut TestAppContext) {
    let bench = bench();
    let window = open(bench.app, cx);
    // Without a model nothing is sent, and the text stays.
    write(window, cx);
    assert!(bench.said.0.lock().unwrap().is_empty());
    choose_a_model(&bench.settings);
    settle(cx);
    write(window, cx);
    assert_eq!(*bench.said.0.lock().unwrap(), ["hellohello to large"]);
}

#[gpui_kit::test]
fn problems_are_shown_until_they_are_put_away(cx: &mut TestAppContext) {
    let window = open(bench().app, cx);
    let problem = ElementId::from(("problem", 0_usize));
    let step = ElementId::from(SharedString::from("put-away-Broken"));
    for id in [problem, step] {
        click(id.clone(), window, cx);
        let is_there = window.update(cx, |_, window, _| window.try_find(id).is_some());
        assert!(!is_there.unwrap());
    }
}

#[gpui_kit::test]
fn the_window_remembers_its_place(cx: &mut TestAppContext) {
    let bench = bench();
    let window = open(bench.app, cx);
    cx.simulate_window_resize(window, size(px(900.), px(700.)));
    settle(cx);
    assert_eq!(bench.memory.now().window, None, "it may still move");
    cx.executor().advance_clock(Duration::from_secs(1));
    settle(cx);
    let place = bench.memory.now().window.unwrap();
    assert_eq!((place.width, place.height), (900., 700.));
}

/// The numbers of the open tabs that can be closed.
fn open_tabs(window: AnyWindowHandle, cx: &mut TestAppContext) -> Vec<usize> {
    let found = window.update(cx, |_, window, _| {
        let numbers = (0..10).filter(|number| window.try_find(("close-tab", *number)).is_some());
        numbers.collect()
    });
    found.unwrap()
}

fn click(id: impl Into<ElementId>, window: AnyWindowHandle, cx: &mut TestAppContext) {
    let clicked = window.update(cx, |_, window, cx| window.click(id, cx));
    clicked.unwrap();
    settle(cx);
}

#[gpui_kit::test]
fn a_thing_has_one_tab_and_a_tab_can_be_closed(cx: &mut TestAppContext) {
    let window = open(bench().app, cx);
    // The new chat took the place of the page with the projects.
    assert_eq!(open_tabs(window, cx), [2]);
    click("Settings", window, cx);
    click("Settings", window, cx);
    assert_eq!(open_tabs(window, cx), [2, 3]);
    click(("close-tab", 3_usize), window, cx);
    assert_eq!(open_tabs(window, cx), [2]);
}

#[gpui_kit::test]
fn closing_a_chat_that_works_asks_first(cx: &mut TestAppContext) {
    let bench = bench();
    choose_a_model(&bench.settings);
    let window = open(bench.app, cx);
    write(window, cx);
    click(("close-tab", 2_usize), window, cx);
    assert_eq!(open_tabs(window, cx), [2]);
    click("ok", window, cx);
    assert!(open_tabs(window, cx).is_empty());
}

#[gpui_kit::test]
fn the_title_bar_shows_the_repository_picked_in_the_panel(cx: &mut TestAppContext) {
    let bench = bench();
    let second = bench.folder.path().join("two").display().to_string();
    let window = open(bench.app, cx);
    let shown = |cx: &mut TestAppContext| {
        let label = window.update(cx, |_, window, _| {
            window.find("repository").label().map(str::to_owned)
        });
        label.unwrap()
    };
    assert_eq!(shown(cx).as_deref(), Some("one"));
    click("Git", window, cx);
    click(SharedString::from(second), window, cx);
    assert_eq!(shown(cx).as_deref(), Some("two"));
}

#[gpui_kit::test]
fn the_user_signs_in_picks_a_model_and_signs_out(cx: &mut TestAppContext) {
    let bench = bench();
    let window = open(bench.app, cx);
    let is_there = |id: &'static str, cx: &mut TestAppContext| {
        let found = window.update(cx, |_, window, _| window.try_find(id).is_some());
        found.unwrap()
    };
    click("model", window, cx);
    click("sign-in", window, cx);
    assert!(!is_there("open-page", cx), "the user is asked first");
    click("ok", window, cx);
    assert!(is_there("open-page", cx));
    bench.provider.entered.notify_one();
    settle(cx);
    assert!(!is_there("open-page", cx));
    click("use-model", window, cx);
    assert_eq!(bench.settings.now().model.unwrap().name, "small");

    click("model", window, cx);
    click("sign-out", window, cx);
    assert!(!is_there("sign-out", cx));
}

#[gpui_kit::test]
fn the_user_looks_at_the_changes_and_undoes_some_of_them(cx: &mut TestAppContext) {
    let bench = bench();
    choose_a_model(&bench.settings);
    let state = bench.app.state.clone();
    let window = open(bench.app, cx);
    write(window, cx);
    let chat = bench.said.1.lock().unwrap().unwrap();
    let file = |path: &str, changed_by_others| ChangedFile {
        path: path.into(),
        patch: format!("--- a/{path}\n+++ b/{path}\n@@ -1 +1 @@\n-old\n+new\n"),
        changed_by_others,
    };
    let files = vec![file("a", false), file("b", false), file("c", true)];
    let open = Arc::new(OpenChanges {
        files,
        may_be_more: false,
    });
    let change = || {
        state.change(|state| {
            state.changes.insert(chat, open.clone());
        });
    };
    change();
    settle(cx);
    click("show-changes", window, cx);
    assert_eq!(open_tabs(window, cx), [2, 3]);
    click("undo", window, cx);
    click(("undo-file", 0_usize), window, cx);
    click("ok", window, cx);
    assert!(state.now().undone.is_empty(), "the chat read it again");
    change();
    settle(cx);
    click("keep", window, cx);
    let decided = bench.decisions.0.lock().unwrap();
    assert_eq!(*decided, [r#"undone except ["a", "c"]"#, "kept"]);
}
