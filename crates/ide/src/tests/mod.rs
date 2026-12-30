//! The window with a made-up app.

mod computer;
mod files;
mod git;
mod health;
mod inline_chat;
mod integrations;
mod intelligence;
mod limit;
mod made_up;
mod made_up_git;
mod made_up_project;
mod made_up_provider;
mod made_up_servers;
mod mcp;
mod models;
mod notifications;
mod runs;
mod search;
mod search_all;
mod sides;
mod specs;
mod steering;
mod terminals;
mod updates;
mod work;

use std::{sync::Arc, time::Duration};

use gpui_kit::{
    px, size, test::TestWindowExt as _, AnyWindowHandle, ElementId, SharedString, TestAppContext,
};
use rusty_app::{
    changes::{ChangedFile, OpenChanges, Stage},
    models::ChosenModel,
    saved::{JsonFile, Saved as _},
    settings::Settings,
};

use self::made_up::{bench, open, settle};

fn choose_a_model(settings: &JsonFile<Settings>) {
    let model = ChosenModel {
        provider: "made-up".into(),
        name: "large".into(),
        label: "Large".into(),
        ..ChosenModel::default()
    };
    let edit = |settings: &mut Settings| settings.model = Some(model.into());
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
    assert_eq!(*bench.said.0.lock().unwrap(), ["hellohello to Large"]);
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

fn is_there(id: impl Into<ElementId>, window: AnyWindowHandle, cx: &mut TestAppContext) -> bool {
    let found = window.update(cx, |_, window, _| window.try_find(id).is_some());
    found.unwrap()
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
    let second = bench.folder.path().join("two");
    let state = bench.app.state.clone();
    let window = open(bench.app, cx);
    let shown = |cx: &mut TestAppContext| {
        let label = window.update(cx, |_, window, _| {
            window.find("repository").label().map(str::to_owned)
        });
        label.unwrap()
    };
    assert_eq!(shown(cx).as_deref(), Some("one · main"));
    click("Git", window, cx);
    click("repository-picker", window, cx);
    cx.simulate_input(window, "TWO");
    settle(cx);
    let confirm = window.update(cx, |_, window, cx| window.press("enter", cx));
    confirm.unwrap();
    settle(cx);
    assert_eq!(shown(cx).as_deref(), Some("two · main"));
    assert_eq!(state.now().repository, Some(second));
}

#[gpui_kit::test]
fn searching_repositories_without_a_match_does_not_change_the_selection(cx: &mut TestAppContext) {
    let bench = bench();
    let state = bench.app.state.clone();
    let window = open(bench.app, cx);
    let selected = state.now().repository;
    click("Git", window, cx);
    click("repository-picker", window, cx);
    cx.simulate_input(window, "no-such-repository");
    settle(cx);
    let confirm = window.update(cx, |_, window, cx| window.press("enter", cx));
    confirm.unwrap();
    settle(cx);
    assert_eq!(state.now().repository, selected);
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
        stage: Stage::Finished,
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
    assert_eq!(*decided, [r#"undone except ["a", "c"]"#, "kept except []"]);
}
