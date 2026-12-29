//! What the chats are as a panel.

use gpui_kit::{
    component::{Icon, IconName},
    *,
};
use rusty_app::chats::ChatId;

use crate::{
    mountable::{Action, Mountable},
    sidebar::{OpenTab, Panel},
    tabs::What,
};

use super::ChatList;

impl EventEmitter<OpenTab> for ChatList {}

impl Mountable for ChatList {
    fn icon(&self) -> Icon {
        Icon::new(IconName::Bot)
    }

    fn title(&self, _: &App) -> SharedString {
        format!("Chats ({})", self.saved.len()).into()
    }

    fn actions(&self) -> Vec<Action<Self>> {
        vec![Action {
            label: "New chat",
            icon: Icon::new(IconName::Plus),
            run: |_, _, cx| cx.emit(OpenTab(What::Chat(ChatId::new()))),
        }]
    }

    fn mount(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.read_list(cx);
    }
}

impl Panel for ChatList {
    fn name(&self) -> &'static str {
        "Chats"
    }

    fn read_again(&mut self, cx: &mut Context<Self>) {
        self.read_list(cx);
    }
}
