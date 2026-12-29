//! The Git panel, with repositories that are always the same.

use std::{path::Path, sync::Mutex};

use async_trait::async_trait;
use gpui_kit::{test::TestWindowExt as _, AnyWindowHandle, TestAppContext};
use rusty_app::{
    chats::ChatId,
    git::{Change, Git, Head, List, ListedFile, Order, Standing},
};

use super::{
    click,
    made_up::{bench, open, settle},
    open_tabs,
};

/// Remembers what it should do, and does nothing. In each repository `a.txt` is changed and `b.txt` is new.
#[derive(Default)]
pub struct MadeUpGit(Mutex<Vec<Order>>);

#[async_trait]
impl Git for MadeUpGit {
    async fn look(&self, _: &Path) -> Result<Standing, String> {
        Ok(Standing {
            head: Head::Branch("main".into()),
            files: vec![changed(), new()].into(),
            changed: 2,
            ..Standing::default()
        })
    }

    async fn lines(&self, _: &Path, file: &ListedFile) -> Result<String, String> {
        Err(format!("{} has no lines.", file.path))
    }

    async fn run(&self, _: &Path, order: Order) -> Result<(), String> {
        let answer = match &order {
            Order::Push => Err("The other side is gone.".into()),
            _ => Ok(()),
        };
        self.0.lock().unwrap().push(order);
        answer
    }
}

fn changed() -> ListedFile {
    ListedFile {
        list: List::Changed,
        path: "a.txt".into(),
        before: None,
        change: Change::Edited,
    }
}

fn new() -> ListedFile {
    ListedFile {
        list: List::New,
        path: "b.txt".into(),
        before: None,
        change: Change::Added,
    }
}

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
    let done = || git.0.lock().unwrap().clone();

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
    assert!(git.0.lock().unwrap().is_empty());
    click("ok", window, cx);
    assert_eq!(*git.0.lock().unwrap(), [Order::Pull]);
}
