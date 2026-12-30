//! The settings for notifications, and what a click on one does.

use gpui_kit::{test::TestWindowExt as _, TestAppContext};
use rusty_app::{
    chats::{ChatId, SavedChat},
    saved::Saved as _,
};

use super::{
    click, is_there,
    made_up::{bench, open, settle},
    open_tabs,
};

#[gpui_kit::test]
fn a_click_on_a_notification_opens_its_chat(cx: &mut TestAppContext) {
    let bench = bench();
    let (chat, state) = (ChatId::new(), bench.app.state.clone());
    *bench.said.6.chat.lock().unwrap() = Some(SavedChat {
        id: chat,
        title: "Tidy up".into(),
        used: "12:00".into(),
        messages: 1,
    });
    let window = open(bench.app, cx);
    assert_eq!(open_tabs(window, cx), [2]);
    for (clicked, tabs) in [(ChatId::new(), vec![2]), (chat, vec![2, 3])] {
        state.change(|state| state.show_chat = Some(clicked));
        settle(cx);
        assert_eq!(state.now().show_chat, None);
        assert_eq!(open_tabs(window, cx), tabs);
    }
}

#[gpui_kit::test]
fn the_user_can_try_one_and_hears_why_it_does_not_work(cx: &mut TestAppContext) {
    let bench = bench();
    let window = open(bench.app, cx);
    click("Settings", window, cx);
    let page = window.update(cx, |_, window, cx| {
        window.within("0-3").click("sidebar-item", cx);
    });
    page.unwrap();
    settle(cx);
    assert!(!is_there("try-notification-result", window, cx));
    click("try-notification", window, cx);
    assert!(is_there("try-notification-result", window, cx));
    assert!(bench.settings.now().notifications.runs);
}
