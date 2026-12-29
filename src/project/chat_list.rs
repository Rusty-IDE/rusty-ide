//! Draws the list of chats.

use gpui_kit::{
    component::{
        button::{Button, ButtonVariants as _},
        h_flex,
        spinner::Spinner,
        v_flex, ActiveTheme as _, IconName, Sizable as _,
    },
    prelude::FluentBuilder as _,
    *,
};

use crate::agent::ChatSummary;

use super::{MainWindow, OpenProject};

pub(super) fn draw(open: &OpenProject, cx: &mut Context<MainWindow>) -> impl IntoElement {
    let chats: Vec<_> = open
        .saved
        .iter()
        .map(|saved| draw_chat(open, saved, cx).into_any_element())
        .collect();
    let new = Button::new("new-chat")
        .ghost()
        .small()
        .icon(IconName::Plus)
        .label("New chat")
        .on_click(cx.listener(|main, _, window, cx| main.new_chat(window, cx)));
    let folder = Button::new("other-folder")
        .ghost()
        .small()
        .icon(IconName::FolderOpen)
        .label("Open folder…")
        .on_click(cx.listener(|main, _, window, cx| main.pick_folder(window, cx)));
    v_flex()
        .w(rems(16.))
        .flex_none()
        .min_h_0()
        .p_2()
        .gap_1()
        .items_start()
        .bg(cx.theme().sidebar)
        .border_r_1()
        .border_color(cx.theme().border)
        .child(new)
        .child(
            v_flex()
                .id("chats")
                .w_full()
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .children(chats),
        )
        .child(folder)
}

fn draw_chat(
    open: &OpenProject,
    saved: &ChatSummary,
    cx: &mut Context<MainWindow>,
) -> impl IntoElement {
    let id = saved.conversation;
    let chat = open.chats.get(&id).map(|open| open.chat.read(cx));
    let needs_answer = chat.is_some_and(|chat| chat.needs_answer());
    let is_working = chat.is_some_and(|chat| chat.is_working());
    let title = saved.title.lines().next().unwrap_or("Chat").to_owned();
    h_flex()
        .id(ElementId::Uuid(id.0))
        .role(Role::Button)
        .aria_label(title.clone())
        .tab_index(0)
        .w_full()
        .flex_none()
        .gap_2()
        .px_2()
        .py_1()
        .text_sm()
        .rounded(cx.theme().radius)
        .cursor_pointer()
        .hover(|line| line.bg(cx.theme().sidebar_accent))
        .when(open.shown == id, |line| line.bg(cx.theme().sidebar_accent))
        .on_click(cx.listener(move |main, _, window, cx| main.open_chat(id, window, cx)))
        .child(div().flex_1().min_w_0().truncate().child(title))
        .when(needs_answer, |line| {
            line.child(div().text_color(cx.theme().warning).child("Asks you"))
        })
        .when(is_working && !needs_answer, |line| {
            line.child(Spinner::new().xsmall())
        })
}
