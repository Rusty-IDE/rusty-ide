//! The page of an open project: the list of its chats (`chat_list.rs`), and the chat that is shown.
//!
//! # State it owns
//! Every chat that was opened. It stays here while the project is open, because its run would stop without it.

mod chat_list;

use std::{collections::HashMap, sync::Arc};

use gpui_kit::{component::h_flex, *};
use rusty_app::{
    chats::{ChatId, SavedChat},
    projects::Project,
};

use crate::{
    chat::{Chat, ChatListChanged},
    shared::Shared,
};

/// See the module.
pub struct ProjectPage {
    shared: Shared,
    project: Arc<Project>,
    /// The saved chats, the one used last first.
    saved: Vec<SavedChat>,
    /// Every chat that was opened.
    chats: HashMap<ChatId, OpenChat>,
    /// The one that is shown.
    shown: ChatId,
}

struct OpenChat {
    chat: Entity<Chat>,
    _subscriptions: [Subscription; 2],
}

impl ProjectPage {
    /// The project with a new chat.
    pub fn new(
        shared: Shared,
        project: Arc<Project>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut page = Self {
            shared,
            project,
            saved: Vec::new(),
            chats: HashMap::new(),
            shown: ChatId::new(),
        };
        page.open_chat(page.shown, window, cx);
        page.list_chats(cx);
        page
    }

    /// What it shows.
    pub fn project(&self) -> &Arc<Project> {
        &self.project
    }

    fn new_chat(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_chat(ChatId::new(), window, cx);
    }

    fn open_chat(&mut self, id: ChatId, window: &mut Window, cx: &mut Context<Self>) {
        self.shown = id;
        cx.notify();
        if self.chats.contains_key(&id) {
            return;
        }
        let (shared, chats) = (self.shared.clone(), self.project.chats().clone());
        let is_saved = self.saved.iter().any(|saved| saved.id == id);
        let chat = cx.new(|cx| Chat::new(id, chats.clone(), shared, window, cx));
        if is_saved {
            chat.update(cx, |chat, cx| chat.load(id, chats, cx));
        }
        let subscriptions = [
            cx.subscribe(&chat, |page, _, _: &ChatListChanged, cx| {
                page.list_chats(cx)
            }),
            // The list shows whether the agent works.
            cx.observe(&chat, |_, _, cx| cx.notify()),
        ];
        let chat = OpenChat {
            chat,
            _subscriptions: subscriptions,
        };
        self.chats.insert(id, chat);
    }

    /// Reads the list of chats again.
    fn list_chats(&self, cx: &mut Context<Self>) {
        let chats = self.project.chats().clone();
        cx.spawn(async move |page, cx| {
            let saved = chats.list().await;
            page.update(cx, |page, cx| match saved {
                Ok(saved) => {
                    page.saved = saved;
                    cx.notify();
                }
                Err(why) => page.shared.tell(why, cx),
            })
        })
        .detach_and_log_err(cx);
    }
}

impl Render for ProjectPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let shown = self.chats.get(&self.shown);
        h_flex()
            .flex_1()
            .min_h_0()
            .size_full()
            .items_stretch()
            .child(self.draw_chat_list(cx))
            .children(shown.map(|open| open.chat.clone()))
    }
}
