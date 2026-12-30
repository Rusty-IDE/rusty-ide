//! The place at the bottom, for the terminals. Hiding it stops nothing in them.

use gpui_kit::{
    component::{Icon, IconName},
    *,
};

use crate::{
    mountable::AnyAction,
    tabs::{Tabs, What},
};

use super::MainWindow;

/// See the module.
pub(super) struct Bottom {
    tabs: Entity<Tabs>,
    is_open: bool,
}

impl Bottom {
    pub fn new(cx: &mut Context<MainWindow>) -> Self {
        let main = cx.weak_entity();
        // Without the window nobody clicks.
        let another = main.clone();
        let buttons = vec![
            AnyAction {
                label: "New terminal",
                icon: Icon::new(IconName::Plus),
                run: std::rc::Rc::new(move |window, cx| {
                    another
                        .update(cx, |main, cx| main.new_terminal(window, cx))
                        .ok();
                }),
            },
            AnyAction {
                label: "Hide",
                icon: Icon::new(IconName::ChevronDown),
                run: std::rc::Rc::new(move |window, cx| {
                    main.update(cx, |main, cx| main.toggle_terminals(window, cx))
                        .ok();
                }),
            },
        ];
        Self {
            tabs: cx.new(|_| Tabs::new("", buttons)),
            is_open: false,
        }
    }

    pub fn follow(&self, window: &mut Window, cx: &mut Context<MainWindow>) -> [Subscription; 2] {
        [
            cx.subscribe_in(&self.tabs, window, MainWindow::duplicate),
            cx.observe_in(&self.tabs, window, |main, _, window, cx| {
                main.bottom_changed(window, cx);
            }),
        ]
    }

    pub fn tabs(&self) -> &Entity<Tabs> {
        &self.tabs
    }

    /// Whether it is seen. Without a terminal there is nothing to see.
    pub fn is_open(&self, cx: &App) -> bool {
        self.is_open && self.tabs.read(cx).in_front().is_some()
    }

    /// Opens the place, and returns it.
    pub fn show(&mut self, cx: &mut Context<MainWindow>) -> &Entity<Tabs> {
        self.is_open = true;
        cx.notify();
        &self.tabs
    }
}

impl MainWindow {
    /// Shows the terminals or hides them. The first one is started when there is none.
    pub(super) fn toggle_terminals(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.bottom.is_open(cx) {
            self.bottom.is_open = false;
            self.sides.update(cx, |sides, cx| sides.focus(window, cx));
        } else if self.bottom.tabs.read(cx).in_front().is_some() {
            let tabs = self.bottom.show(cx);
            tabs.update(cx, |tabs, cx| tabs.focus(window, cx));
        } else {
            self.new_terminal(window, cx);
        }
        cx.notify();
    }

    fn new_terminal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(open) = &self.open {
            let folder = open.project.folder().to_owned();
            self.open_another(What::Terminal(folder), window, cx);
        }
    }

    /// The last terminal was closed, so the keys go back to the other tabs.
    fn bottom_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let is_empty = self.bottom.tabs.read(cx).in_front().is_none();
        if self.bottom.is_open && is_empty {
            self.bottom.is_open = false;
            self.sides.update(cx, |sides, cx| sides.focus(window, cx));
        }
        cx.notify();
    }
}
