//! Makes the tabs. This is the one place that knows every kind of them.

use std::{path::PathBuf, rc::Rc};

use gpui_kit::*;
use rusty_app::chats::ChatId;

use crate::{
    sidebar::OpenTab,
    tabs::{
        changes::ChangesTab,
        chat::{Chat, ChatListChanged, ShowChanges, ShowRun},
        conflict::ConflictTab,
        difference::Difference,
        file::{ChatOpened, FileTab},
        health::{self, HealthTab},
        history::HistoryTab,
        integrations::IntegrationsPage,
        library::{Kind, LibraryPage, Wanted},
        mcp::McpPage,
        projects::{OpenFolder, ProjectsPage},
        runs::RunsTab,
        settings::SettingsPage,
        specs::{self, SpecsTab},
        terminal::{Ended, OpenLink, TerminalTab},
        AnyTab, What,
    },
};

use super::{MainWindow, OpenProject};

impl MainWindow {
    /// `None` for something of a project while none is open.
    pub(super) fn make(
        &self,
        what: &What,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Rc<dyn AnyTab>> {
        let shared = self.shared.clone();
        Some(match what {
            What::Projects => Rc::new(self.make_projects(window, cx)),
            What::Settings => Rc::new(cx.new(|cx| SettingsPage::new(shared, window, cx))),
            What::Integrations => Rc::new(cx.new(|cx| IntegrationsPage::new(shared, window, cx))),
            What::CodeHealth => Rc::new(self.make_health(window, cx)?),
            What::Specs => Rc::new(self.make_specs(window, cx)?),
            What::Runs => Rc::new(self.make_runs(window, cx)?),
            What::McpServers => {
                let project = &self.open.as_ref()?.project;
                Rc::new(cx.new(|cx| McpPage::new(project, shared, cx)))
            }
            What::Library(kind) => Rc::new(self.make_library(*kind, window, cx)?),
            What::File(path) => Rc::new(self.make_file(path.clone(), window, cx)),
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

    fn make_file(
        &self,
        path: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<FileTab> {
        let project = self.open.as_ref().map(|open| open.project.clone());
        let tab = cx.new(|cx| FileTab::new(path, project, self.shared.clone(), window, cx));
        let opened = cx.subscribe_in(&tab, window, |_, _, opened, window, cx| {
            let ChatOpened(chat) = opened;
            follow_chat(chat, window, cx);
        });
        // It lives as long as the tab.
        opened.detach();
        tab
    }

    fn make_runs(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<Entity<RunsTab>> {
        let (project, shared) = (&self.open.as_ref()?.project, self.shared.clone());
        let tab = cx.new(|cx| RunsTab::new(project, shared, window, cx));
        open_what_it_wants(&tab, window, cx);
        Some(tab)
    }

    fn make_projects(&self, window: &mut Window, cx: &mut Context<Self>) -> Entity<ProjectsPage> {
        let page = cx.new(|cx| ProjectsPage::new(self.shared.clone(), cx));
        let open = cx.subscribe_in(&page, window, |main, _, wanted, window, cx| {
            let OpenFolder(folder) = wanted;
            main.open_folder(folder.clone(), window, cx);
        });
        // It lives as long as the page.
        open.detach();
        page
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
            Wanted::Chat(skill) => main.chat_with(skill, "", window, cx),
        });
        // It lives as long as the page.
        wanted.detach();
        Some(page)
    }

    fn make_health(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Entity<HealthTab>> {
        let (project, shared) = (&self.open.as_ref()?.project, self.shared.clone());
        let tab = cx.new(|cx| HealthTab::new(project, shared, window, cx));
        let wanted = cx.subscribe_in(&tab, window, |main, _, wanted, window, cx| match wanted {
            health::Wanted::See(place) => main.go_to(place.clone(), window, cx),
            health::Wanted::Improve { skill, message } => {
                main.chat_with(skill, message, window, cx);
            }
        });
        // It lives as long as the tab.
        wanted.detach();
        Some(tab)
    }

    fn make_specs(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<Entity<SpecsTab>> {
        let (project, shared) = (&self.open.as_ref()?.project, self.shared.clone());
        let tab = cx.new(|cx| SpecsTab::new(project, shared, cx));
        let wanted = cx.subscribe_in(&tab, window, |main, _, wanted, window, cx| match wanted {
            specs::Wanted::Edit(file) => main.open(What::File(file.clone()), window, cx),
            specs::Wanted::Chat { skill, message } => main.chat_with(skill, message, window, cx),
        });
        // It lives as long as the tab.
        wanted.detach();
        Some(tab)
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

    pub(super) fn make_chat(
        &self,
        id: ChatId,
        open: &OpenProject,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<Chat> {
        let waits = self.shared.app.memory.now().waits;
        // The list may not be read yet when a chat is opened that waits for a limit.
        let is_saved = open.chats.read(cx).has(id) || waits.iter().any(|wait| wait.chat == id);
        let shared = self.shared.clone();
        let chat = cx.new(|cx| Chat::new(id, &open.project, shared, window, cx));
        if is_saved {
            chat.update(cx, |chat, cx| chat.load(window, cx));
        }
        follow_chat(&chat, window, cx);
        chat
    }
}

/// Does what a chat asks for.
fn follow_chat(chat: &Entity<Chat>, window: &mut Window, cx: &mut Context<MainWindow>) {
    let id = chat.read(cx).id();
    let changed = cx.subscribe(chat, |main, _, _: &ChatListChanged, cx| {
        main.sidebar
            .update(cx, |sidebar, cx| sidebar.read_again(cx));
    });
    let show = cx.subscribe_in(chat, window, move |main, _, _: &ShowChanges, window, cx| {
        let chat = What::Chat(id);
        main.sides
            .update(cx, |sides, cx| sides.keep_visible(&chat, cx));
        main.open(What::Changes(id), window, cx);
    });
    let run = cx.subscribe_in(chat, window, move |main, _, _: &ShowRun, window, cx| {
        main.show_run(id, window, cx);
    });
    // They live as long as the chat.
    changed.detach();
    show.detach();
    run.detach();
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
