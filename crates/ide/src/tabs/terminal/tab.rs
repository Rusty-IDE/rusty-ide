//! What a terminal is as a tab.

use gpui_kit::{
    component::{Icon, IconName},
    *,
};
use rusty_app::terminals::Terminal;

use crate::{
    mountable::{Action, Mountable},
    shared::name_of,
    tabs::{Features, Tab},
    theme,
};

use super::TerminalTab;

impl Mountable for TerminalTab {
    fn title(&self, _: &App) -> SharedString {
        let title = self.news.title.clone();
        let title = title.filter(|title| !title.trim().is_empty());
        title.unwrap_or_else(|| name_of(&self.folder)).into()
    }

    fn icon(&self) -> Icon {
        theme::terminal_icon()
    }

    fn actions(&self) -> Vec<Action<Self>> {
        vec![
            Action {
                label: "Search",
                icon: Icon::new(IconName::Search),
                run: Self::open_find,
            },
            Action {
                label: "Clear",
                icon: Icon::new(IconName::Close),
                run: Self::clear,
            },
        ]
    }
}

impl Tab for TerminalTab {
    fn features(&self, _: &App) -> Features {
        Features {
            can_duplicate: true,
            ..Features::default()
        }
    }

    fn loses(&self, _: &App) -> Option<&'static str> {
        let is_busy = self.terminal.as_ref().is_some_and(Terminal::is_busy);
        is_busy.then_some("A program still runs in a terminal. It stops when you go on.")
    }

    fn shown(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.focus.focus(window, cx);
    }
}
