//! The field for searching in a terminal.

use gpui_kit::{
    component::{
        button::{Button, ButtonVariants as _},
        h_flex,
        input::{Escape, Input, InputEvent, InputState},
        ActiveTheme as _, IconName, Sizable as _,
    },
    *,
};
use rusty_app::terminals::Where;

use super::TerminalTab;

/// See the module.
pub(super) struct Find {
    text: Entity<InputState>,
    /// There is no such text.
    is_missing: bool,
    _follows: Subscription,
}

impl TerminalTab {
    pub(super) fn open_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = cx.new(|cx| InputState::new(window, cx).placeholder("Search"));
        text.update(cx, |text, cx| text.focus(window, cx));
        let follows = cx.subscribe(&text, |tab, _, event, cx| match event {
            InputEvent::Change => tab.find(Where::FromEnd, cx),
            // What was printed last is at the end, so the next one is above.
            InputEvent::PressEnter { shift: false, .. } => tab.find(Where::Above, cx),
            InputEvent::PressEnter { .. } => tab.find(Where::Below, cx),
            InputEvent::Focus | InputEvent::Blur => {}
        });
        self.find = Some(Find {
            text,
            is_missing: false,
            _follows: follows,
        });
        cx.notify();
    }

    fn close_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.find = None;
        self.focus.focus(window, cx);
        cx.notify();
    }

    fn find(&mut self, place: Where, cx: &mut Context<Self>) {
        if let Some((find, terminal)) = self.find.as_mut().zip(self.terminal.as_ref()) {
            let text = find.text.read(cx).value();
            find.is_missing = !terminal.find(&text, place) && !text.is_empty();
            cx.notify();
        }
    }

    pub(super) fn draw_find(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let find = self.find.as_ref()?;
        let button = |id: &'static str, label: &'static str, icon| {
            Button::new(id).ghost().xsmall().icon(icon).tooltip(label)
        };
        let missing = find.is_missing.then(|| {
            div()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child("Not found")
        });
        let bar = h_flex()
            .flex_none()
            .w_full()
            .px_2()
            .py_1()
            .gap_1()
            .border_b_1()
            .border_color(cx.theme().border)
            .on_action(cx.listener(|tab, _: &Escape, window, cx| tab.close_find(window, cx)))
            .child(div().flex_1().child(Input::new(&find.text).small()))
            .children(missing)
            .child(
                button("find-above", "The one above", IconName::ChevronUp)
                    .on_click(cx.listener(|tab, _, _, cx| tab.find(Where::Above, cx))),
            )
            .child(
                button("find-below", "The one below", IconName::ChevronDown)
                    .on_click(cx.listener(|tab, _, _, cx| tab.find(Where::Below, cx))),
            )
            .child(
                button("find-close", "Close", IconName::Close)
                    .on_click(cx.listener(|tab, _, window, cx| tab.close_find(window, cx))),
            );
        Some(bar)
    }
}
