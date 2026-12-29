//! What the user picks for a message, and the pages with skills and workflows.

use gpui_kit::{
    test::TestWindowExt as _, AnyWindowHandle, ElementId, SharedString, TestAppContext,
};
use rusty_app::chats::{Mode, Wish, WorkflowWish};

use super::{
    choose_a_model, click, is_there,
    made_up::{bench, open, settle},
    open_tabs, write,
};

pub fn pick(menu: &'static str, item: usize, window: AnyWindowHandle, cx: &mut TestAppContext) {
    click(menu, window, cx);
    let item = ElementId::from(item);
    let picked = window.update(cx, |_, window, cx| {
        window.within("popup-menu").click(item, cx);
    });
    picked.unwrap();
    settle(cx);
}

#[gpui_kit::test]
fn what_the_user_picks_goes_with_the_message(cx: &mut TestAppContext) {
    let bench = bench();
    choose_a_model(&bench.settings);
    let window = open(bench.app, cx);
    pick("mode", 1, window, cx);
    pick("mode", 0, window, cx);
    pick("skill", 0, window, cx);
    pick("workflow", 1, window, cx);
    write(window, cx);
    let expected = Wish {
        mode: Mode::Work,
        skill: Some("release".into()),
        workflow: Some(WorkflowWish::Start("release".into())),
        goal: None,
    };
    assert_eq!(*bench.said.2.lock().unwrap(), [expected]);
}

#[gpui_kit::test]
fn a_slash_shows_what_can_be_typed(cx: &mut TestAppContext) {
    let bench = bench();
    choose_a_model(&bench.settings);
    let window = open(bench.app, cx);
    cx.simulate_input(window, "/go");
    settle(cx);
    assert!(!is_there("/investigate", window, cx));
    click("/goal", window, cx);
    cx.simulate_input(window, "it works");
    let sent = window.update(cx, |_, window, cx| window.press("enter", cx));
    sent.unwrap();
    settle(cx);
    assert_eq!(*bench.said.0.lock().unwrap(), ["it works to large"]);
}

#[gpui_kit::test]
fn a_workflow_is_changed_and_written_with_the_agent(cx: &mut TestAppContext) {
    let bench = bench();
    choose_a_model(&bench.settings);
    let window = open(bench.app, cx);
    click("Workflows", window, cx);
    // The made-up one cannot be copied, which is told.
    click(SharedString::from("edit-release"), window, cx);
    assert!(is_there(("problem", 1_usize), window, cx));
    assert_eq!(open_tabs(window, cx), [2, 3]);
    click("write-with-agent", window, cx);
    assert_eq!(open_tabs(window, cx), [2, 3, 4]);
    write(window, cx);
    let wishes = bench.said.2.lock().unwrap();
    assert_eq!(wishes[0].skill.as_deref(), Some("workflow-author"));
}
