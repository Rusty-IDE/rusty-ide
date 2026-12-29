//! Makes the tabs and the panels. This is the one place that knows every kind of them.

use std::{path::PathBuf, rc::Rc, sync::Arc};

use gpui_kit::*;
use rusty_app::{chats::ChatId, projects::Project, state::PlaceInFile, terminals::Link};

use crate::{
    shared::follow,
    sidebar::{
        chats::ChatList,
        files::{FileTree, Moved},
        git::Repositories,
        AnyPanel, OpenTab,
    },
    tabs::{
        changes::ChangesTab,
        chat::{Chat, ChatListChanged, ShowChanges},
        conflict::ConflictTab,
        difference::Difference,
        file::FileTab,
        history::HistoryTab,
        integrations::IntegrationsPage,
        library::{Kind, LibraryPage, Wanted},
        projects::{OpenFolder, ProjectsPage},
        settings::SettingsPage,
        terminal::{Ended, OpenLink, TerminalTab},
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
                let open = cx.subscribe_in(&page, window, |main, _, wanted, window, cx| {
                    let OpenFolder(folder) = wanted;
                    main.open_folder(folder.clone(), window, cx);
                });
                open.detach();
                Rc::new(page)
            }
            What::Settings => Rc::new(cx.new(|cx| SettingsPage::new(shared, cx))),
            What::Integrations => Rc::new(cx.new(|cx| IntegrationsPage::new(shared, window, cx))),
            What::Library(kind) => Rc::new(self.make_library(*kind, window, cx)?),
            What::File(path) => {
                Rc::new(cx.new(|cx| FileTab::new(path.clone(), shared, window, cx)))
            }
            What::Terminal(folder) => Rc::new(self.make_terminal(folder.clone(), window, cx)),
            What::Difference(file) => {
                let project = &self.open.as_ref()?.project;
                let tab = cx.new(|cx| Difference::new(file.clone(), project, cx));
                open_what_it_wants(&tab, window, cx);
                Rc::new(tab)
            }
            What::Conflict(file) => {
                let project = &self.open.as_ref()?.project;
                let tab = cx.new(|cx| ConflictTab::new(file.clone(), project, shared, cx));
                open_what_it_wants(&tab, window, cx);
                Rc::new(tab)
            }
            What::History(past) => {
                let project = &self.open.as_ref()?.project;
                Rc::new(cx.new(|cx| HistoryTab::new(past.clone(), project, shared, cx)))
            }
            What::Changes(chat) => {
                let project = &self.open.as_ref()?.project;
                Rc::new(cx.new(|cx| ChangesTab::new(*chat, project, shared, cx)))
            }
            What::Chat(id) => Rc::new(self.make_chat(*id, self.open.as_ref()?, window, cx)),
        })
    }

    fn make_library(
        &self,
        kind: Kind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Entity<LibraryPage>> {
        let (project, shared) = (&self.open.as_ref()?.project, self.shared.clone());
        let page = cx.new(|cx| LibraryPage::new(kind, project, shared, cx));
        let wanted = cx.subscribe_in(&page, window, |main, _, wanted, window, cx| match wanted {
            Wanted::Edit(file) => main.open(What::File(file.clone()), window, cx),
            Wanted::Chat(skill) => main.chat_with(skill, window, cx),
        });
        // It lives as long as the page.
        wanted.detach();
        Some(page)
    }

    /// Opens a new chat with this skill.
    fn chat_with(&self, skill: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(open) = &self.open else {
            return;
        };
        let id = ChatId::new();
        let chat = self.make_chat(id, open, window, cx);
        chat.update(cx, |chat, cx| chat.pick_skill(skill, cx));
        self.tabs.update(cx, |tabs, cx| {
            tabs.add(What::Chat(id), Rc::new(chat), window, cx);
        });
    }

    fn make_terminal(
        &self,
        folder: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<TerminalTab> {
        let terminal = cx.new(|cx| TerminalTab::new(folder, self.shared.clone(), cx));
        let ended = cx.subscribe_in(&terminal, window, |main, tab, _: &Ended, window, cx| {
            let tab = tab.entity_id();
            let place = main.bottom.tabs().clone();
            place.update(cx, |tabs, cx| tabs.close_view(tab, window, cx));
        });
        let link = cx.subscribe_in(&terminal, window, |main, _, link: &OpenLink, window, cx| {
            main.open_link(&link.0, window, cx);
        });
        // They live as long as the terminal.
        ended.detach();
        link.detach();
        terminal
    }

    fn open_link(&mut self, link: &Link, window: &mut Window, cx: &mut Context<Self>) {
        match link {
            Link::Web(address) => cx.open_url(address),
            Link::File { path, line } => {
                let place = line.map(|line| PlaceInFile {
                    path: path.clone(),
                    line,
                });
                self.shared.app.state.change(|state| state.go_to = place);
                self.open(What::File(path.clone()), window, cx);
            }
        }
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

/// Opens a tab whenever this one asks for it.
fn open_what_it_wants<T: EventEmitter<OpenTab>>(
    tab: &Entity<T>,
    window: &mut Window,
    cx: &mut Context<MainWindow>,
) {
    let wanted = cx.subscribe_in(tab, window, |main, _, wanted: &OpenTab, window, cx| {
        main.open(wanted.0.clone(), window, cx);
    });
    // It lives as long as the tab.
    wanted.detach();
}
