//! The place beside the tabs, for the panels of the open project.
//!
//! # What it does
//! Shows one panel at a time, with a line above it for its title and its buttons. `panel.rs` says what a panel is. Each has a
//! folder: [`files`], [`chats`], [`git`] and [`search`]. In it, `mod.rs` has the state and the logic, `panel.rs` what it is as a [`Panel`],
//! and `view.rs` draws it.
//!
//! # State it owns
//! The panels of the open project, and which one is shown. This stays the same when another project is opened.
//!
//! # Why it is built this way
//! Like the place for the tabs, it knows only the interface. A new panel is a folder here, and a line in `window/open.rs`.

pub mod chats;
pub mod files;
pub mod git;
mod panel;
pub mod search;

use std::rc::Rc;

use gpui_kit::{
    component::{
        button::{Button, ButtonVariants as _},
        h_flex, v_flex, ActiveTheme as _, Icon, Sizable as _,
    },
    *,
};

use crate::shared::heading;

pub use self::panel::{AnyPanel, OpenTab, Panel};

/// See the module.
pub struct Sidebar {
    panels: Vec<Rc<dyn AnyPanel>>,
    /// The place of the one that is shown, if any.
    shown: Option<usize>,
    _follows: Vec<Subscription>,
}

impl EventEmitter<OpenTab> for Sidebar {}

impl Sidebar {
    /// Without a project there are no panels.
    pub fn new() -> Self {
        Self {
            panels: Vec::new(),
            shown: Some(0),
            _follows: Vec::new(),
        }
    }

    /// Takes the panels of another project.
    pub fn mount(
        &mut self,
        panels: Vec<Rc<dyn AnyPanel>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self._follows = panels.iter().flat_map(|panel| panel.follow(cx)).collect();
        for before in &self.panels {
            before.unmount(window, cx);
        }
        for panel in &panels {
            panel.mount(window, cx);
        }
        self.panels = panels;
        cx.notify();
    }

    /// The agent may have changed something.
    pub fn read_again(&self, cx: &mut App) {
        for panel in &self.panels {
            panel.read_again(cx);
        }
    }

    /// Whether a panel is shown now.
    pub fn is_open(&self) -> bool {
        self.panel_shown().is_some()
    }

    /// Shows the panel in this place.
    pub fn show(&mut self, place: usize, cx: &mut Context<Self>) {
        self.shown = Some(place);
        cx.notify();
    }

    /// Shows the panel in this place, or hides it when it is shown.
    pub fn toggle(&mut self, place: usize, cx: &mut Context<Self>) {
        self.shown = (self.shown != Some(place)).then_some(place);
        cx.notify();
    }

    /// The name and icon of each panel, and whether it is shown, for the rail.
    pub fn buttons(&self, cx: &App) -> Vec<(&'static str, Icon, bool)> {
        let panels = self.panels.iter().enumerate();
        let buttons = panels.map(|(place, panel)| {
            let is_shown = self.shown == Some(place);
            (panel.name(cx), panel.icon(cx), is_shown)
        });
        buttons.collect()
    }

    fn panel_shown(&self) -> Option<&Rc<dyn AnyPanel>> {
        self.panels.get(self.shown?)
    }

    fn draw_heading(panel: &dyn AnyPanel, cx: &App) -> impl IntoElement + use<> {
        let buttons = panel.actions(cx).into_iter().map(|action| {
            Button::new(action.label)
                .ghost()
                .xsmall()
                .icon(action.icon)
                .tooltip(action.label)
                .on_click(move |_, window, cx| (action.run)(window, cx))
        });
        h_flex()
            .h(rems(2.25))
            .flex_none()
            .px_3()
            .justify_between()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(heading(panel.title(cx), cx))
            .child(h_flex().children(buttons))
    }
}

impl Render for Sidebar {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let shown = self.panel_shown();
        let shown = shown.map(|panel| (Self::draw_heading(panel.as_ref(), cx), panel.view()));
        let sidebar = v_flex().size_full().bg(cx.theme().sidebar);
        match shown {
            Some((heading, view)) => sidebar
                .child(heading)
                .child(div().flex_1().min_h_0().child(view)),
            None => sidebar,
        }
    }
}
