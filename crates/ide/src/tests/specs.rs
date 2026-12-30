//! The Specs tab, with real files of a made-up project.

use std::fs;

use gpui_kit::{test::TestWindowExt as _, ElementId, SharedString, TestAppContext};
use rusty_app::{chats::GoalWish, git::Order};

use super::{
    choose_a_model, click, is_there,
    made_up::{bench, open, settle, Bench},
    open_tabs,
};

const TASKS: &str = "# Tasks\n\n## Phase 1\n\n- [x] **T1** One\n- [ ] **T2** Two\n  Do `it`.\n";

fn named(id: &str) -> SharedString {
    id.to_owned().into()
}

/// The repository `one` has a change with two tasks.
fn bench_with_specs() -> Bench {
    let bench = bench();
    let change = bench.folder.path().join("one/specs/changes/0001-albums");
    fs::create_dir_all(&change).unwrap();
    let head = "---\ntitle: Albums\nstatus: planned\nbranch: spec/0001-albums\n---\n";
    fs::write(change.join("change.md"), head).unwrap();
    fs::write(change.join("spec.md"), "# Albums\n").unwrap();
    fs::write(change.join("tasks.md"), TASKS).unwrap();
    choose_a_model(&bench.settings);
    bench
}

#[gpui_kit::test]
fn a_task_is_ticked_and_the_agent_builds_the_rest(cx: &mut TestAppContext) {
    let bench = bench_with_specs();
    let window = open(bench.app, cx);
    click("Specs", window, cx);
    assert!(is_there(named("spec Albums"), window, cx));
    let pick = window.update(cx, |_, window, cx| {
        // After the spec.
        window.within("spec-documents").click(1_usize, cx);
    });
    pick.unwrap();
    settle(cx);
    click(("about-task", 1_usize), window, cx);
    click(ElementId::from(("task", 1_usize)), window, cx);
    let file = "one/specs/changes/0001-albums/tasks.md";
    let ticked = fs::read_to_string(bench.folder.path().join(file)).unwrap();
    assert_eq!(ticked, TASKS.replace("- [ ]", "- [x]"));
    click("Build", window, cx);
    let send = window.update(cx, |_, window, cx| window.press("enter", cx));
    send.unwrap();
    settle(cx);
    let said = bench.said.0.lock().unwrap();
    let start = "The change in one/specs/changes/0001-albums is built";
    assert!(said[0].starts_with(start), "{said:?}");
    let wishes = bench.said.2.lock().unwrap();
    assert_eq!(wishes[0].skill.as_deref(), Some("spec"));
    assert_eq!(wishes[0].goal, Some(GoalWish::Set));
}

#[gpui_kit::test]
fn a_new_change_gets_a_branch_and_is_shown(cx: &mut TestAppContext) {
    let bench = bench_with_specs();
    let window = open(bench.app, cx);
    click("Specs", window, cx);
    click("new-change", window, cx);
    click("begin-change", window, cx);
    assert!(is_there("begin-change", window, cx), "it needs a title");
    cx.simulate_input(window, "Rotate photos");
    click("begin-change", window, cx);
    assert!(!is_there("begin-change", window, cx));
    assert!(is_there(named("spec Rotate photos"), window, cx));
    let branch = Order::Create("spec/0002-rotate-photos".into());
    assert_eq!(*bench.git.orders.lock().unwrap(), [branch]);
    let before = open_tabs(window, cx).len();
    click("edit-document", window, cx);
    assert_eq!(open_tabs(window, cx).len(), before + 1);
}
