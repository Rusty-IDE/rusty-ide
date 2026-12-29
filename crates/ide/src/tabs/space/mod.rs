//! The place where the tabs are open.
//!
//! # What it does
//! Holds the open tabs, shows the one in front, and draws the strip above it (`strip.rs`).
//!
//! # State it owns
//! Which tabs are open, their order, and the one in front.
//!
//! # Why it is built this way
//! It knows only the interface, not what kinds of tabs there are. The [window](crate::window) makes them.
//!
//! # Known weaknesses
//! Two tabs side by side, as in the first Rusty, are not possible yet.

mod strip;

use std::{collections::BTreeSet, rc::Rc};

use gpui_kit::{
    component::{v_flex, ActiveTheme as _, WindowExt as _},
    *,
};

use crate::{mountable::AnyAction, CloseTab};

use super::{AnyTab, State, What};

/// See the module.
pub struct Tabs {
    /// Says what to do while nothing is open.
    hint: &'static str,
    /// The buttons behind the tabs.
    buttons: Vec<AnyAction>,
    open: Vec<Open>,
    /// The number of the one in front.
    shown: usize,
    /// So that every tab has a number of its own.
    opened: usize,
}

struct Open {
    number: usize,
    what: What,
    tab: Rc<dyn AnyTab>,
    _follows: Subscription,
}

/// The user wants a second tab with the same thing.
pub struct Duplicate(pub What);

impl EventEmitter<Duplicate> for Tabs {}

impl Tabs {
    pub fn new(hint: &'static str, buttons: Vec<AnyAction>) -> Self {
        Self {
            hint,
            buttons,
            open: Vec::new(),
            shown: 0,
            opened: 0,
        }
    }

    /// Gives the keys to the tab in front.
    pub fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(place) = self.place_shown() {
            self.open[place].tab.clone().shown(window, cx);
        }
    }

    /// Closes the tab that shows this, because it has no use any more.
    pub fn close_view(&mut self, view: EntityId, window: &mut Window, cx: &mut Context<Self>) {
        let is_it = |open: &&Open| open.tab.view().entity_id() == view;
        if let Some(number) = self.open.iter().find(is_it).map(|open| open.number) {
            self.close(number, window, cx);
        }
    }

    /// Goes to the tab with this. `false` when there is none.
    pub fn show(&mut self, what: &What, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let place = self.open.iter().position(|open| open.what == *what);
        if let Some(place) = place {
            self.bring_to_front(place, window, cx);
        }
        place.is_some()
    }

    /// Opens a tab behind the one in front, and goes to it.
    pub fn add(
        &mut self,
        what: What,
        tab: Rc<dyn AnyTab>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.opened += 1;
        let place = self.place_shown().map_or(0, |shown| shown + 1);
        let open = Open {
            number: self.opened,
            what,
            _follows: tab.observe(cx),
            tab: tab.clone(),
        };
        self.open.insert(place, open);
        tab.mount(window, cx);
        self.bring_to_front(place, window, cx);
    }

    /// What is open.
    pub fn all(&self) -> impl Iterator<Item = &What> {
        self.open.iter().map(|open| &open.what)
    }

    /// What is in front.
    pub fn in_front(&self) -> Option<&What> {
        self.place_shown().map(|shown| &self.open[shown].what)
    }

    /// How the tab with this is, if there is one.
    pub fn state(&self, what: &What, cx: &App) -> Option<State> {
        let open = self.open.iter().find(|open| open.what == *what)?;
        Some(open.tab.state(cx))
    }

    /// Everything that would be lost if all tabs were closed, each in a sentence.
    pub fn loses(&self, cx: &App) -> BTreeSet<&'static str> {
        let tabs = self.open.iter();
        tabs.filter_map(|open| open.tab.loses(cx)).collect()
    }

    /// Closes these tabs without asking.
    pub fn close_all(
        &mut self,
        these: impl Fn(&What) -> bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let numbers = self.open.iter().filter(|open| these(&open.what));
        for number in numbers.map(|open| open.number).collect::<Vec<_>>() {
            self.close(number, window, cx);
        }
    }

    /// Closes the tab in front, as the user wants.
    pub fn close_in_front(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.want_to_close(self.shown, window, cx);
    }

    /// Asks first when something would be lost.
    fn want_to_close(&mut self, number: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(open) = self.open.iter().find(|open| open.number == number) else {
            return;
        };
        if !open.tab.features(cx).can_close {
            return;
        }
        let Some(loses) = open.tab.loses(cx) else {
            self.close(number, window, cx);
            return;
        };
        let (tabs, title) = (cx.entity(), open.tab.title(cx));
        window.open_alert_dialog(cx, move |dialog, _, _| {
            let tabs = tabs.clone();
            dialog
                .confirm()
                .title(format!("Close “{title}”?"))
                .description(loses)
                .ok_text("Close")
                .on_ok(move |_, window, cx| {
                    tabs.update(cx, |tabs, cx| tabs.close(number, window, cx));
                    true
                })
        });
    }

    fn close(&mut self, number: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(place) = self.open.iter().position(|open| open.number == number) else {
            return;
        };
        let closed = self.open.remove(place);
        closed.tab.unmount(window, cx);
        cx.notify();
        if self.shown == number && !self.open.is_empty() {
            self.bring_to_front(place.min(self.open.len() - 1), window, cx);
        }
    }

    fn bring_to_front(&mut self, place: usize, window: &mut Window, cx: &mut Context<Self>) {
        let open = &self.open[place];
        self.shown = open.number;
        open.tab.clone().shown(window, cx);
        cx.notify();
    }

    fn place_shown(&self) -> Option<usize> {
        self.open.iter().position(|open| open.number == self.shown)
    }
}

impl Render for Tabs {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = match self.place_shown() {
            Some(shown) => self.open[shown].tab.view().into_any_element(),
            None => v_flex()
                .size_full()
                .items_center()
                .justify_center()
                .text_color(cx.theme().muted_foreground)
                .child(self.hint)
                .into_any_element(),
        };
        v_flex()
            .size_full()
            .min_w_0()
            .on_action(cx.listener(|tabs, _: &CloseTab, window, cx| {
                tabs.close_in_front(window, cx);
            }))
            .children(self.draw_strip(cx))
            .child(div().flex_1().min_h_0().w_full().child(body))
    }
}
