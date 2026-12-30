//! The Runs tab.

use std::time::Duration;

use gpui_kit::TestAppContext;
use rusty_app::{chats::ChatId, runs::Ending};

use super::{
    choose_a_model, click, is_there,
    made_up::{bench, open, settle, Bench},
    made_up_project::run,
    open_tabs, write,
};

/// Two runs of a chat, the last one first.
fn with_runs(bench: &Bench, chat: ChatId, last: Ending) {
    let runs = vec![
        run(chat, "Second", last),
        run(chat, "First", Ending::Failed),
    ];
    *bench.said.3 .0.lock().unwrap() = runs;
}

#[gpui_kit::test]
fn a_run_shows_its_steps_and_what_is_known_about_one(cx: &mut TestAppContext) {
    let bench = bench();
    with_runs(&bench, ChatId::new(), Ending::Done);
    let window = open(bench.app, cx);
    click("Runs", window, cx);
    click("run First, 12:00", window, cx);
    assert!(is_there("step 1 Model", window, cx));
    click("step 2 read_file", window, cx);
    assert!(is_there("as-saved", window, cx));
    click("step 2 read_file", window, cx);
    assert!(!is_there("as-saved", window, cx));
    click("all-runs", window, cx);
    assert!(is_there("run Second, 12:00", window, cx));
    click("run Second, 12:00", window, cx);
    click("open-chat", window, cx);
    assert_eq!(open_tabs(window, cx), [2, 3, 4]);
}

#[gpui_kit::test]
fn runs_are_found_by_their_words_and_their_ending(cx: &mut TestAppContext) {
    let bench = bench();
    with_runs(&bench, ChatId::new(), Ending::Done);
    let window = open(bench.app, cx);
    click("Runs", window, cx);
    click("only-Failed", window, cx);
    assert!(is_there("run First, 12:00", window, cx));
    assert!(!is_there("run Second, 12:00", window, cx));
    click("only-All", window, cx);
    assert!(is_there("run Second, 12:00", window, cx));
}

#[gpui_kit::test]
fn a_chat_shows_its_last_run_which_is_followed_until_it_ends(cx: &mut TestAppContext) {
    let bench = bench();
    choose_a_model(&bench.settings);
    let (state, said) = (bench.app.state.clone(), bench.said.clone());
    let window = open(bench.app, cx);
    assert!(
        !is_there("show-run", window, cx),
        "there is nothing to show"
    );
    write(window, cx);
    let chat = said.1.lock().unwrap().unwrap();
    *said.3 .0.lock().unwrap() = vec![run(chat, "It works", Ending::Working)];
    click("show-run", window, cx);
    assert!(is_there("step 2 read_file", window, cx));
    assert_eq!(state.now().show_run, None, "it is shown");

    *said.3 .0.lock().unwrap() = vec![run(chat, "It is over", Ending::Done)];
    cx.executor().advance_clock(Duration::from_secs(1));
    settle(cx);
    // The new one has another number, so the old one is gone from the list.
    assert!(is_there("run It is over, 12:00", window, cx));
}
