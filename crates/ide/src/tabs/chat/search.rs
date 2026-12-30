//! Finds a text in what the user and the agent said.

use gpui_kit::{
    component::{
        button::{Button, ButtonVariants as _},
        h_flex,
        input::{Escape, Input, InputEvent, InputState},
        ActiveTheme as _, IconName, Sizable as _,
    },
    *,
};
use rusty_app::chats::said_with;

use crate::Find;

use super::Chat;

/// What the user looks for, and where it is.
pub struct Search {
    field: Entity<InputState>,
    /// The places in the list with it.
    found: Vec<usize>,
    /// The one of these that is shown.
    at: usize,
    _follows: Subscription,
}

impl Search {
    fn place(&self) -> Option<usize> {
        self.found.get(self.at).copied()
    }

    fn count(&self, cx: &App) -> String {
        match self.found.len() {
            _ if self.field.read(cx).value().trim().is_empty() => String::new(),
            0 => "Not found".into(),
            all => format!("{} of {all}", self.at + 1),
        }
    }
}

impl Chat {
    pub(super) fn find(&mut self, _: &Find, window: &mut Window, cx: &mut Context<Self>) {
        let field = match &self.search {
            Some(search) => search.field.clone(),
            None => self.open_search(window, cx),
        };
        field.update(cx, |field, cx| {
            field.focus(window, cx);
            field.select_all(window, cx);
        });
        cx.notify();
    }

    fn open_search(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Entity<InputState> {
        let field = cx.new(|cx| InputState::new(window, cx).placeholder("Find in this chat"));
        let follows = cx.subscribe(&field, |chat, _, event, cx| match event {
            InputEvent::Change => chat.search_anew(cx),
            InputEvent::PressEnter { shift, .. } => {
                chat.go_to_match(if *shift { Step::Back } else { Step::On }, cx);
            }
            InputEvent::Focus | InputEvent::Blur => {}
        });
        self.search = Some(Search {
            field: field.clone(),
            found: Vec::new(),
            at: 0,
            _follows: follows,
        });
        field
    }

    /// Begins with the first match after what the user sees now.
    fn search_anew(&mut self, cx: &mut Context<Self>) {
        self.look_for_matches(cx);
        let top = self.list.read(cx).logical_scroll_top().item_ix;
        if let Some(search) = &mut self.search {
            let after = search.found.iter().position(|place| *place >= top);
            search.at = after.unwrap_or_default();
        }
        self.show_match(cx);
    }

    /// The chat may say more now.
    pub(super) fn look_for_matches(&mut self, cx: &App) {
        if let Some(search) = &mut self.search {
            let wanted = search.field.read(cx).value();
            search.found = said_with(self.conversation.items(), wanted.trim());
            search.at = search.at.min(search.found.len().saturating_sub(1));
        }
    }

    fn go_to_match(&mut self, step: Step, cx: &mut Context<Self>) {
        if let Some(search) = self.search.as_mut().filter(|one| !one.found.is_empty()) {
            let all = search.found.len();
            search.at = match step {
                Step::On => (search.at + 1) % all,
                Step::Back => (search.at + all - 1) % all,
            };
        }
        self.show_match(cx);
    }

    fn show_match(&self, cx: &mut Context<Self>) {
        if let Some(place) = self.search.as_ref().and_then(Search::place) {
            self.list
                .update(cx, |list, cx| list.scroll_to_item(place, cx));
        }
        cx.notify();
    }

    fn end_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search = None;
        self.focus(window, cx);
        cx.notify();
    }

    /// The match that is shown stands out.
    pub(super) fn mark_match(&self, place: usize, item: AnyElement, cx: &App) -> AnyElement {
        let shown = self.search.as_ref().and_then(Search::place);
        if shown == Some(place) {
            let color = cx.theme().warning;
            let marked = div().w_full().border_1().border_color(color);
            marked.child(item).into_any_element()
        } else {
            item
        }
    }

    pub(super) fn draw_search(&self, cx: &mut Context<Self>) -> Option<Div> {
        let search = self.search.as_ref()?;
        let close = cx.listener(|chat, _, window, cx| chat.end_search(window, cx));
        let leave = cx.listener(|chat, _: &Escape, window, cx| chat.end_search(window, cx));
        let button = |id, icon, tip| Button::new(id).ghost().xsmall().icon(icon).tooltip(tip);
        let back = cx.listener(|chat, _, _, cx| chat.go_to_match(Step::Back, cx));
        let on = cx.listener(|chat, _, _, cx| chat.go_to_match(Step::On, cx));
        let bar = h_flex()
            .flex_none()
            .px_4()
            .py_1()
            .gap_2()
            .border_b_1()
            .border_color(cx.theme().border)
            .on_action(leave)
            .child(div().flex_1().child(Input::new(&search.field).small()))
            .child(
                div()
                    .id("matches")
                    .test_support()
                    .aria_label(search.count(cx))
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(search.count(cx)),
            )
            .child(button("match-before", IconName::ChevronUp, "Previous match").on_click(back))
            .child(button("match-after", IconName::ChevronDown, "Next match").on_click(on))
            .child(button("end-search", IconName::Close, "Close").on_click(close));
        Some(bar)
    }
}

#[derive(Clone, Copy)]
enum Step {
    On,
    Back,
}
