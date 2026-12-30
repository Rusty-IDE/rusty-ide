//! Draws the strip with the tabs.

use gpui_kit::{
    component::{
        button::{Button, ButtonVariants as _},
        h_flex,
        menu::{PopupMenu, PopupMenuItem},
        tab::{self, TabBar},
        ActiveTheme as _, IconName, Sizable as _,
    },
    *,
};

use crate::tabs::State;

use super::{Duplicate, Move, Open, Tabs};

/// A longer title is cut.
const WIDEST: Pixels = px(220.);

impl Tabs {
    pub(super) fn draw_strip(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let shown = self.place_shown()?;
        let tabs = self.open.iter().map(|open| draw_tab(open, cx));
        let tabs: Vec<_> = tabs.collect();
        let (menu_for, moves) = (cx.entity(), cx.entity());
        Some(
            TabBar::new("tabs")
                .max_width(WIDEST)
                .menu(self.open.len() > 1)
                .selected_index(shown)
                .children(tabs)
                .suffix(self.draw_buttons())
                .on_click(cx.listener(|tabs, place: &usize, window, cx| {
                    tabs.bring_to_front(*place, window, cx);
                }))
                .on_reorder(move |from, to, _, cx| {
                    moves.update(cx, |tabs, cx| tabs.reorder(from, to, cx));
                })
                .context_menu(move |place, menu, _, cx| Self::menu(&menu_for, place, menu, cx)),
        )
    }

    fn draw_buttons(&self) -> impl IntoElement + use<> {
        let buttons = self.buttons.iter().map(|action| {
            let run = action.run.clone();
            Button::new(action.label)
                .ghost()
                .xsmall()
                .icon(action.icon.clone())
                .tooltip(action.label)
                .on_click(move |_, window, cx| run(window, cx))
        });
        h_flex().px_1().children(buttons)
    }

    fn reorder(&mut self, from: usize, to: usize, cx: &mut Context<Self>) {
        let moved = self.open.remove(from);
        self.open.insert(to, moved);
        cx.notify();
    }

    /// What can be done with a tab.
    fn menu(tabs: &Entity<Self>, place: usize, menu: PopupMenu, cx: &App) -> PopupMenu {
        let Some(open) = tabs.read(cx).open.get(place) else {
            return menu;
        };
        let (features, number) = (open.tab.features(cx), open.number);
        let own = open.tab.actions(cx).into_iter().map(|action| {
            PopupMenuItem::new(action.label)
                .icon(action.icon)
                .on_click(move |_, window, cx| (action.run)(window, cx))
        });
        let menu = own.fold(menu, PopupMenu::item);
        let (what, duplicates) = (open.what.clone(), tabs.clone());
        let duplicate = PopupMenuItem::new("Duplicate")
            .disabled(!features.can_duplicate)
            .on_click(move |_, _, cx| {
                duplicates.update(cx, |_, cx| cx.emit(Duplicate(what.clone())));
            });
        let closes = tabs.clone();
        let close = PopupMenuItem::new("Close")
            .disabled(!features.can_close)
            .on_click(move |_, window, cx| {
                closes.update(cx, |tabs, cx| tabs.want_to_close(number, window, cx));
            });
        let (moves, tabs) = (tabs.clone(), tabs.read(cx));
        let move_away = tabs.neighbour.as_ref().map(|neighbour| {
            PopupMenuItem::new(neighbour.label)
                .disabled(!tabs.can_move(cx))
                .on_click(move |_, _, cx| moves.update(cx, |_, cx| cx.emit(Move(number))))
        });
        let menu = menu.separator().item(duplicate);
        move_away
            .into_iter()
            .fold(menu, PopupMenu::item)
            .item(close)
    }
}

fn draw_tab(open: &Open, cx: &mut Context<Tabs>) -> tab::Tab {
    let (number, title) = (open.number, open.tab.title(cx));
    let color = match open.tab.state(cx) {
        State::Quiet | State::Paused => cx.theme().muted_foreground,
        State::Working => cx.theme().primary,
        State::Asks => cx.theme().warning,
    };
    let icon = open.tab.icon(cx).small().text_color(color);
    let close = open.tab.features(cx).can_close.then(|| {
        Button::new(("close-tab", number))
            .ghost()
            .xsmall()
            .icon(IconName::Close)
            .tooltip("Close")
            .on_click(cx.listener(move |tabs, _, window, cx| {
                cx.stop_propagation();
                tabs.want_to_close(number, window, cx);
            }))
    });
    tab::Tab::new()
        .label(title)
        .prefix(h_flex().pl_2().child(icon))
        .suffix(h_flex().pr_1().children(close))
}
