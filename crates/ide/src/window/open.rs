//! Puts the panels in the sidebar, and opens the tabs, which `make.rs` makes.

use std::{rc::Rc, sync::Arc};

use gpui_kit::*;
use rusty_app::{chats::ChatId, projects::Project, state::PlaceInFile, terminals::Link};

use crate::{
    shared::follow,
    sidebar::{
        chats::ChatList,
        files::{FileTree, Moved},
        git::Repositories,
        AnyPanel,
    },
    tabs::What,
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
        let files = cx.new(|cx| FileTree::new(shared.clone(), project.clone(), cx));
        let moved = cx.subscribe_in(&files, window, |main, _, moved, window, cx| {
            main.file_moved(moved, window, cx);
        });
        // It lives as long as the tree.
        moved.detach();
        let panels: Vec<Rc<dyn AnyPanel>> = vec![
            Rc::new(files),
            Rc::new(chats.clone()),
            Rc::new(cx.new(|cx| Repositories::new(shared, project.clone(), window, cx))),
        ];
        self.sidebar
            .update(cx, |sidebar, cx| sidebar.mount(panels, window, cx));
        let repositories = follow(project.repositories().changes(), cx);
        // It lives as long as the project is open.
        cx.observe(&repositories, |_, _, cx| cx.notify()).detach();
        self.open = Some(OpenProject {
            project,
            repositories,
            chats,
        });
    }

    /// The tabs go along with a file or folder that has another place now.
    fn file_moved(&mut self, moved: &Moved, window: &mut Window, cx: &mut Context<Self>) {
        let is_old =
            |what: &What| matches!(what, What::File(path) if path.starts_with(&moved.from));
        let open: Vec<_> = self
            .tabs
            .read(cx)
            .all()
            .filter(|what| is_old(what))
            .cloned()
            .collect();
        self.close_all(is_old, window, cx);
        let Some(to) = &moved.to else {
            return;
        };
        for what in open {
            if let Some(new) = what.moved(&moved.from, to) {
                self.open(new, window, cx);
            }
        }
    }

    /// Goes to the tab with this, or opens one.
    pub(super) fn open(&mut self, what: What, window: &mut Window, cx: &mut Context<Self>) {
        // Another terminal is wanted, not one that may be busy.
        let is_open = !matches!(what, What::Terminal(_))
            && self
                .tabs
                .update(cx, |tabs, cx| tabs.show(&what, window, cx));
        if !is_open {
            self.open_another(what, window, cx);
        }
    }

    /// Opens a tab, even when there is one with the same thing.
    pub(super) fn open_another(&mut self, what: What, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(tab) = self.make(&what, window, cx) {
            let place = if matches!(what, What::Terminal(_)) {
                self.bottom.show(cx)
            } else {
                &self.tabs
            };
            place.update(cx, |tabs, cx| tabs.add(what, tab, window, cx));
        }
    }

    /// Opens a file at a line.
    pub(super) fn go_to(
        &mut self,
        place: PlaceInFile,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let file = What::File(place.path.clone());
        self.shared
            .app
            .state
            .change(|state| state.go_to = Some(place));
        self.open(file, window, cx);
    }

    /// Opens a new chat with this skill. The user can change the message, and sends it.
    pub(super) fn chat_with(
        &self,
        skill: &str,
        message: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(open) = &self.open else {
            return;
        };
        let id = ChatId::new();
        let chat = self.make_chat(id, open, window, cx);
        chat.update(cx, |chat, cx| {
            chat.pick_skill(skill, cx);
            chat.write(message, window, cx);
        });
        self.tabs.update(cx, |tabs, cx| {
            tabs.add(What::Chat(id), Rc::new(chat), window, cx);
        });
    }

    pub(super) fn open_link(&mut self, link: &Link, window: &mut Window, cx: &mut Context<Self>) {
        match link {
            Link::Web(address) => cx.open_url(address),
            Link::File { path, line } => {
                let path = path.clone();
                match *line {
                    Some(line) => self.go_to(PlaceInFile { path, line }, window, cx),
                    None => self.open(What::File(path), window, cx),
                }
            }
        }
    }
}
