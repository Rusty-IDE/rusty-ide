//! Makes the tabs and the panels. This is the one place that knows every kind of them.

use std::{rc::Rc, sync::Arc};

use gpui_kit::*;
use rusty_app::{chats::ChatId, projects::Project};

use crate::{
    sidebar::{chats::ChatList, files::FileTree, git::Repositories, AnyPanel},
    tabs::{
        changes::ChangesTab,
        chat::{Chat, ChatListChanged, ShowChanges},
        file::FileTab,
        projects::ProjectsPage,
        settings::SettingsPage,
        AnyTab, What,
    },
};

use super::{MainWindow, OpenProject};

impl MainWindow {
    /// Puts the panels of a project in the sidebar, in the order of the rail.
    pub(super) fn mount_panels(
        &mut self,
        project: Arc<Project>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (shared, tabs) = (self.shared.clone(), self.tabs.clone());
        let chats = cx.new(|cx| ChatList::new(shared.clone(), project.clone(), tabs, cx));
        let panels: Vec<Rc<dyn AnyPanel>> = vec![
            Rc::new(cx.new(|cx| FileTree::new(shared.clone(), project.clone(), cx))),
            Rc::new(chats.clone()),
            Rc::new(cx.new(|cx| Repositories::new(shared, project.clone(), cx))),
        ];
        self.sidebar
            .update(cx, |sidebar, cx| sidebar.mount(panels, window, cx));
        self.open = Some(OpenProject { project, chats });
    }

    /// Goes to the tab with this, or opens one.
    pub(super) fn open(&mut self, what: What, window: &mut Window, cx: &mut Context<Self>) {
        let is_open = self
            .tabs
            .update(cx, |tabs, cx| tabs.show(&what, window, cx));
        if !is_open {
            self.open_another(what, window, cx);
        }
    }

    /// Opens a tab, even when there is one with the same thing.
    pub(super) fn open_another(&mut self, what: What, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(tab) = self.make(&what, window, cx) {
            self.tabs
                .update(cx, |tabs, cx| tabs.add(what, tab, window, cx));
        }
    }

    /// `None` for something of a project while none is open.
    fn make(
        &self,
        what: &What,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Rc<dyn AnyTab>> {
        let shared = self.shared.clone();
        Some(match what {
            What::Projects => {
                let page = cx.new(|cx| ProjectsPage::new(shared, cx));
                let done =
                    cx.subscribe_in(&page, window, |main, _, _: &DismissEvent, window, cx| {
                        main.close_all(|what| *what == What::Projects, window, cx);
                    });
                done.detach();
                Rc::new(page)
            }
            What::Settings => Rc::new(cx.new(|cx| SettingsPage::new(shared, cx))),
            What::File(path) => {
                let files = self.open.as_ref()?.project.files().clone();
                Rc::new(cx.new(|cx| FileTab::new(path.clone(), files, window, cx)))
            }
            What::Changes(chat) => {
                let project = &self.open.as_ref()?.project;
                Rc::new(cx.new(|cx| ChangesTab::new(*chat, project, shared, cx)))
            }
            What::Chat(id) => Rc::new(self.make_chat(*id, self.open.as_ref()?, window, cx)),
        })
    }

    fn make_chat(
        &self,
        id: ChatId,
        open: &OpenProject,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<Chat> {
        let is_saved = open.chats.read(cx).has(id);
        let shared = self.shared.clone();
        let chat = cx.new(|cx| Chat::new(id, &open.project, shared, window, cx));
        if is_saved {
            chat.update(cx, |chat, cx| chat.load(cx));
        }
        let changed = cx.subscribe(&chat, |main, _, _: &ChatListChanged, cx| {
            main.sidebar
                .update(cx, |sidebar, cx| sidebar.read_again(cx));
        });
        let show = cx.subscribe_in(
            &chat,
            window,
            move |main, _, _: &ShowChanges, window, cx| {
                main.open(What::Changes(id), window, cx);
            },
        );
        // They live as long as the chat.
        changed.detach();
        show.detach();
        chat
    }
}
