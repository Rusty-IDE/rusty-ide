//! The place for the tabs, which can be split into two sides.
//!
//! # What it does
//! Shows (`view.rs`) one [`Tabs`], or two beside each other with an edge between them that can be dragged. The user moves a tab from one
//! to the other.
//!
//! # State it owns
//! The two sides, and which one the user worked in last. New tabs open there.
//!
//! # Why it is built this way
//! A side without tabs is not shown, so nobody has to open or close one.
//!
//! # Known weaknesses
//! - There are two sides at most, and a tab cannot be dragged from one to the other.
//! - A list that does not keep its own place begins at the top again after its tab was moved.

mod view;

use std::{collections::BTreeSet, rc::Rc, sync::Arc};

use gpui_kit::{component::resizable::ResizableState, *};
use rusty_app::{memory::Memory, saved::Saved};

use super::{space::Move, AnyTab, Duplicate, Neighbour, State, Tabs, What};

/// What the user sees while nothing is open.
const HINT: &str = "Pick a file or a chat on the left.";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

impl Side {
    fn other(self) -> Self {
        match self {
            Self::Left => Self::Right,
            Self::Right => Self::Left,
        }
    }
}

/// See the module.
pub struct Sides {
    left: Entity<Tabs>,
    right: Entity<Tabs>,
    in_use: Side,
    /// How wide they are.
    edge: Entity<ResizableState>,
    memory: Arc<dyn Saved<Memory>>,
    _follows: Vec<Subscription>,
}

impl EventEmitter<Duplicate> for Sides {}

impl Sides {
    pub fn new(
        memory: Arc<dyn Saved<Memory>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let left = cx.new(|_| Tabs::new(HINT, Vec::new()));
        let right = cx.new(|_| Tabs::new(HINT, Vec::new()));
        for (tabs, to, label) in [
            (&left, &right, "Move to the right"),
            (&right, &left, "Move to the left"),
        ] {
            let tabs_there = to.downgrade();
            let neighbour = Neighbour { tabs_there, label };
            tabs.update(cx, |tabs, _| tabs.put_beside(neighbour));
        }
        let mut follows = Vec::new();
        for (side, tabs) in [(Side::Left, &left), (Side::Right, &right)] {
            follows.extend([
                cx.observe_in(tabs, window, |sides, _, window, cx| {
                    sides.leave_empty_side(window, cx);
                }),
                cx.subscribe(tabs, move |sides, _, wanted: &Duplicate, cx| {
                    sides.in_use = side;
                    cx.emit(Duplicate(wanted.0.clone()));
                }),
                cx.subscribe_in(tabs, window, move |sides, _, wanted: &Move, window, cx| {
                    sides.move_tab(side, Some(wanted.0), window, cx);
                }),
            ]);
        }
        Self {
            left,
            right,
            in_use: Side::Left,
            edge: cx.new(|_| ResizableState::default()),
            memory,
            _follows: follows,
        }
    }

    pub fn tabs(&self, side: Side) -> &Entity<Tabs> {
        match side {
            Side::Left => &self.left,
            Side::Right => &self.right,
        }
    }

    pub fn both(&self) -> [&Entity<Tabs>; 2] {
        [&self.left, &self.right]
    }

    pub fn in_use(&self) -> Side {
        self.in_use
    }

    /// New tabs open on this side from now on.
    pub fn use_side(&mut self, side: Side, cx: &mut Context<Self>) {
        if self.in_use != side {
            self.in_use = side;
            cx.notify();
        }
    }

    /// Goes to the tab with this, on any side. `false` when there is none.
    pub fn show(&mut self, what: &What, window: &mut Window, cx: &mut Context<Self>) -> bool {
        // The same file may be on both sides.
        let found = [self.in_use, self.in_use.other()].into_iter().find(|side| {
            let tabs = self.tabs(*side).clone();
            tabs.update(cx, |tabs, cx| tabs.show(what, window, cx))
        });
        if let Some(side) = found {
            self.use_side(side, cx);
        }
        found.is_some()
    }

    /// Opens a tab on the side in use, and goes to it.
    pub fn add(
        &mut self,
        what: What,
        tab: Rc<dyn AnyTab>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_empty(Side::Left, cx) && self.is_empty(Side::Right, cx) {
            self.use_side(Side::Left, cx);
        }
        let tabs = self.tabs(self.in_use).clone();
        tabs.update(cx, |tabs, cx| tabs.add(what, tab, window, cx));
    }

    /// What opens next goes to the other side than this one, which so stays visible.
    pub fn keep_visible(&mut self, what: &What, cx: &mut Context<Self>) {
        let shows = |side: &Side| self.tabs(*side).read(cx).in_front() == Some(what);
        let side = [Side::Left, Side::Right].into_iter().find(shows);
        if let (true, Some(side)) = (self.is_split(cx), side) {
            self.use_side(side.other(), cx);
        }
    }

    /// Moves the tab in front of the side in use to the other side.
    pub fn move_in_front(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.move_tab(self.in_use, None, window, cx);
    }

    /// Goes to the other side, if there is one.
    pub fn switch(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_split(cx) {
            self.use_side(self.in_use.other(), cx);
            self.focus(window, cx);
        }
    }

    /// Gives the keys to the tab in front of the side in use.
    pub fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        let tabs = self.tabs(self.in_use).clone();
        tabs.update(cx, |tabs, cx| tabs.focus(window, cx));
    }

    /// Closes the tab in front of the side in use, as the user wants.
    pub fn close_in_front(&self, window: &mut Window, cx: &mut Context<Self>) {
        let tabs = self.tabs(self.in_use).clone();
        tabs.update(cx, |tabs, cx| tabs.close_in_front(window, cx));
    }

    /// Whether the user sees it on one of the sides.
    pub fn is_in_front(&self, what: &What, cx: &App) -> bool {
        let mut both = self.both().into_iter();
        both.any(|tabs| tabs.read(cx).in_front() == Some(what))
    }

    /// How the tab with this is, if there is one.
    pub fn state(&self, what: &What, cx: &App) -> Option<State> {
        let mut both = self.both().into_iter();
        both.find_map(|tabs| tabs.read(cx).state(what, cx))
    }

    /// Everything that would be lost if all tabs were closed, each in a sentence.
    pub fn loses(&self, cx: &App) -> BTreeSet<&'static str> {
        let both = self.both().into_iter();
        both.flat_map(|tabs| tabs.read(cx).loses(cx)).collect()
    }

    fn is_empty(&self, side: Side, cx: &App) -> bool {
        self.tabs(side).read(cx).in_front().is_none()
    }

    fn is_split(&self, cx: &App) -> bool {
        !self.is_empty(Side::Left, cx) && !self.is_empty(Side::Right, cx)
    }

    /// Moves a tab away from this side, or the one in front. The only tab stays where it is.
    fn move_tab(
        &mut self,
        from: Side,
        number: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (tabs, there) = (self.tabs(from).clone(), self.tabs(from.other()).clone());
        let moved = tabs.update(cx, |tabs, cx| {
            tabs.can_move(cx)
                .then(|| tabs.take(number, window, cx))
                .flatten()
        });
        if let Some((what, tab)) = moved {
            self.use_side(from.other(), cx);
            there.update(cx, |tabs, cx| tabs.put(what, tab, window, cx));
        }
    }

    /// The last tab of the side in use was closed or moved away.
    fn leave_empty_side(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let other = self.in_use.other();
        if self.is_empty(self.in_use, cx) && !self.is_empty(other, cx) {
            self.use_side(other, cx);
            self.focus(window, cx);
        }
        cx.notify();
    }
}
