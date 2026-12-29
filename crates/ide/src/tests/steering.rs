//! How hard the model thinks, pausing, and Auto mode.

use gpui_kit::TestAppContext;
use rusty_app::{models::Effort, saved::Saved as _, settings::Settings};

use super::{
    choose_a_model, click, is_there,
    made_up::{bench, open, settle},
    work::pick,
    write,
};

#[gpui_kit::test]
fn the_user_picks_how_hard_the_model_thinks(cx: &mut TestAppContext) {
    let bench = bench();
    choose_a_model(&bench.settings);
    let window = open(bench.app, cx);
    assert!(!is_there("effort", window, cx), "this model has no choice");
    let edit = |settings: &mut Settings| {
        settings.model.as_mut().unwrap().efforts = vec![Effort::Low, Effort::High];
    };
    bench.settings.change(Box::new(edit)).unwrap();
    settle(cx);
    let effort = || bench.settings.now().model.unwrap().effort;
    pick("effort", 2, window, cx);
    assert_eq!(effort(), Some(Effort::High));
    pick("effort", 0, window, cx);
    assert_eq!(effort(), None);
}

#[gpui_kit::test]
fn a_run_is_paused_and_goes_on(cx: &mut TestAppContext) {
    let bench = bench();
    choose_a_model(&bench.settings);
    let window = open(bench.app, cx);
    assert!(!is_there("pause", window, cx), "nothing works");
    write(window, cx);
    click("pause", window, cx);
    assert!(!is_there("pause", window, cx));
    click("go-on", window, cx);
    assert!(is_there("pause", window, cx));
}

#[gpui_kit::test]
fn auto_mode_is_confirmed_before_it_is_on(cx: &mut TestAppContext) {
    let bench = bench();
    let window = open(bench.app, cx);
    let is_on = || bench.settings.now().auto_mode;
    click("auto-mode", window, cx);
    assert!(!is_on(), "the user is asked first");
    click("cancel", window, cx);
    assert!(!is_on());
    click("auto-mode", window, cx);
    click("ok", window, cx);
    assert!(is_on());
    click("auto-mode", window, cx);
    assert!(!is_on(), "turning it off needs no question");
}
