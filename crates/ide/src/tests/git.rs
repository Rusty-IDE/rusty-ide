//! The Git panel and its tabs, with repositories that are always the same.

use std::sync::atomic::Ordering;

use gpui_kit::{test::TestWindowExt as _, AnyWindowHandle, TestAppContext};
use rusty_app::{
    chats::ChatId,
    git::{Order, Solution, Undone},
};

use super::{
    click,
    made_up::{bench, open, settle},
    made_up_git::{branch, changed, new},
    open_tabs,
};

fn is_there(id: &'static str, window: AnyWindowHandle, cx: &mut TestAppContext) -> bool {
    let found = window.update(cx, |_, window, _| window.try_find(id).is_some());
    found.unwrap()
}

#[gpui_kit::test]
fn the_user_stages_discards_and_commits(cx: &mut TestAppContext) {
    let bench = bench();
    let git = bench.git.clone();
    let window = open(bench.app, cx);
    click("Git", window, cx);
    let done = || git.orders.lock().unwrap().clone();

    click("stage Changed a.txt", window, cx);
    assert_eq!(done(), [Order::Stage(vec![changed()])]);
    // Without a message there is no commit.
    click("commit", window, cx);
    assert_eq!(done().len(), 1);
    click("discard Changed a.txt", window, cx);
    assert_eq!(done().len(), 1);
    click("ok", window, cx);
    assert_eq!(done()[1], Order::Discard(vec![changed()]));

    click("commit-message", window, cx);
    cx.simulate_input(window, "first");
    click("commit", window, cx);
    let commit = Order::Commit {
        message: "first".into(),
        with: vec![changed(), new()],
    };
    assert_eq!(done()[2], commit);
    // The message is used up.
    click("commit", window, cx);
    assert_eq!(done().len(), 3);
}

#[gpui_kit::test]
fn a_file_opens_in_a_tab_and_a_problem_is_shown(cx: &mut TestAppContext) {
    let bench = bench();
    let window = open(bench.app, cx);
    click("Git", window, cx);
    let before = open_tabs(window, cx).len();
    click("Changed a.txt", window, cx);
    click("Changed a.txt", window, cx);
    assert_eq!(open_tabs(window, cx).len(), before + 1);
    assert!(!is_there("put-away-problem", window, cx));
    click("push", window, cx);
    settle(cx);
    assert!(is_there("put-away-problem", window, cx));
    click("put-away-problem", window, cx);
    assert!(!is_there("put-away-problem", window, cx));
}

#[gpui_kit::test]
fn a_pull_asks_first_while_the_agent_works(cx: &mut TestAppContext) {
    let bench = bench();
    let (git, state) = (bench.git.clone(), bench.app.state.clone());
    let window = open(bench.app, cx);
    click("Git", window, cx);
    state.change(|state| {
        state.working.insert(ChatId::new());
    });
    settle(cx);
    click("pull", window, cx);
    assert!(git.orders.lock().unwrap().is_empty());
    click("ok", window, cx);
    assert_eq!(*git.orders.lock().unwrap(), [Order::Pull]);
}

#[gpui_kit::test]
fn the_branches_are_in_a_dialog(cx: &mut TestAppContext) {
    let bench = bench();
    let git = bench.git.clone();
    let window = open(bench.app, cx);
    click("Git", window, cx);
    let done = || git.orders.lock().unwrap().clone();

    click("branches", window, cx);
    // The current one does nothing.
    click("branch main", window, cx);
    click("branch other", window, cx);
    assert_eq!(done(), [Order::Switch(branch("other"))]);
    click("branches", window, cx);
    click("merge other", window, cx);
    assert_eq!(done()[1..], [Order::Merge("other".into())]);
    for (button, order) in [
        ("rebase other", Order::Rebase("other".into())),
        ("delete other", Order::Delete("other".into())),
    ] {
        let before = done().len();
        click("branches", window, cx);
        click(button, window, cx);
        assert_eq!(done().len(), before, "it asks first");
        click("ok", window, cx);
        assert_eq!(done()[before..], [order]);
    }
    click("branches", window, cx);
    cx.simulate_input(window, "new");
    settle(cx);
    assert!(!is_there("branch other", window, cx));
    click("new-branch", window, cx);
    click("ok", window, cx);
    assert_eq!(done()[4..], [Order::Create("new".into())]);
}

#[gpui_kit::test]
fn a_conflict_is_solved_part_by_part(cx: &mut TestAppContext) {
    let bench = bench();
    let git = bench.git.clone();
    git.merges.store(true, Ordering::Relaxed);
    let window = open(bench.app, cx);
    click("Git", window, cx);
    let done = || git.orders.lock().unwrap().clone();

    assert!(!is_there("commit", window, cx));
    click("resolve", window, cx);
    click("take-both-1", window, cx);
    click("solve", window, cx);
    assert!(done().is_empty(), "one is not decided");
    click("all-theirs", window, cx);
    click("solve", window, cx);
    let solved = Order::Solve {
        path: "a.txt".into(),
        solution: Solution::Text("one\ntwo\n2\nthree\n4\n".into()),
    };
    assert_eq!(done(), [solved]);
    click("give-up", window, cx);
    assert_eq!(done().len(), 1);
    click("ok", window, cx);
    assert_eq!(done()[1], Order::GiveUp);
}

#[gpui_kit::test]
fn the_user_goes_back_to_a_commit(cx: &mut TestAppContext) {
    let bench = bench();
    let git = bench.git.clone();
    let window = open(bench.app, cx);
    click("Git", window, cx);
    click("history", window, cx);
    let done = || git.orders.lock().unwrap().clone();

    // The first one is selected. There is nothing after it.
    assert!(!is_there("reset-keep", window, cx));
    click("revert", window, cx);
    assert_eq!(done(), [Order::Revert("here-0".into())]);
    click("commit here-2", window, cx);
    for (button, undone) in [
        ("reset-keep", Undone::Kept),
        ("reset-drop", Undone::Dropped),
    ] {
        let before = done().len();
        click(button, window, cx);
        assert_eq!(done().len(), before, "it asks first");
        click("ok", window, cx);
        let commit = "here-2".into();
        assert_eq!(done()[before..], [Order::Reset { commit, undone }]);
    }
}

#[gpui_kit::test]
fn another_branch_is_only_looked_at(cx: &mut TestAppContext) {
    let window = open(bench().app, cx);
    click("Git", window, cx);
    click("branches", window, cx);
    click("history other", window, cx);
    assert!(is_there("commit other-0", window, cx));
    assert!(!is_there("revert", window, cx));
}
