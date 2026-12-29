//! What a chat is as a tab.

use gpui_kit::{
    component::{Icon, IconName},
    *,
};
use rusty_app::chats::{Item, Pace};

use crate::{
    mountable::{Action, Mountable},
    tabs::{State, Tab},
};

use super::Chat;

impl Mountable for Chat {
    /// What the user said first.
    fn title(&self, _: &App) -> SharedString {
        let mut items = self.conversation.items().iter();
        let first = items.find_map(|item| match item {
            Item::User(text) => text.lines().next(),
            _ => None,
        });
        first.unwrap_or("New chat").to_owned().into()
    }

    fn icon(&self) -> Icon {
        Icon::new(IconName::Bot)
    }

    fn actions(&self) -> Vec<Action<Self>> {
        vec![Action {
            label: "Stop the agent",
            icon: Icon::new(IconName::CircleX),
            run: |chat, _, _| chat.conversation.stop(),
        }]
    }

    fn unmount(&mut self, _: &mut Window, _: &mut Context<Self>) {
        self.conversation.stop();
    }
}

impl Tab for Chat {
    fn state(&self, _: &App) -> State {
        if self.conversation.asks().is_some() {
            State::Asks
        } else {
            match self.conversation.pace() {
                Pace::Quiet => State::Quiet,
                Pace::Working | Pace::Pausing => State::Working,
                Pace::Paused => State::Paused,
            }
        }
    }

    fn loses(&self, _: &App) -> Option<&'static str> {
        let works = self.conversation.is_working();
        works.then_some("The agent still works in this chat. It stops when you close it.")
    }

    fn shown(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.text.update(cx, |text, cx| text.focus(window, cx));
    }
}
