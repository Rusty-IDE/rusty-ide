//! Puts the panels in the sidebar, and opens the tabs, which `make.rs` makes.

use std::{rc::Rc, sync::Arc};

use gpui_kit::*;
use rusty_app::{
    chats::{waiting, ChatId},
    projects::Project,
    state::PlaceInFile,
    terminals::Link,
};

use crate::{
    shared::follow,
    sidebar::{
        chats::ChatList,
        files::{FileTree, Moved},
        git::Repositories,
        search::SearchPanel,
        AnyPanel,
    },
    tabs::{Side, What},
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
        let (shared, sides) = (self.shared.clone(), self.sides.clone());
        let chats = cx.new(|cx| ChatList::new(shared.clone(), project.clone(), sides, cx));
        let files = cx.new(|cx| FileTree::new(shared.clone(), project.clone(), cx));
        let moved = cx.subscribe_in(&files, window, |main, _, moved, window, cx| {
            main.file_moved(moved, window, cx);
        });
        // It lives as long as the tree.
        moved.detach();
        let search = cx.new(|cx| SearchPanel::new(shared.clone(), project.clone(), window, cx));
        let panels: Vec<Rc<dyn AnyPanel>> = vec![
            Rc::new(files),
            Rc::new(chats.clone()),
            Rc::new(cx.new(|cx| Repositories::new(shared, project.clone(), window, cx))),
            Rc::new(search.clone()),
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
            search,
        });
    }

    /// Opens the chats that go on by themselves when a limit starts again. They cannot do that while they are closed.
    pub(super) fn open_waiting(&self, window: &Window, cx: &mut Context<Self>) {
        let Some(open) = &self.open else {
            return;
        };
        let (project, memory) = (open.project.clone(), self.shared.app.memory.now());
        cx.spawn_in(window, async move |main, cx| {
            let waiting = waiting(project.chats().as_ref(), &memory).await;
            main.update_in(cx, |main, window, cx| {
                let now = main.open.as_ref().map(|open| &open.project);
                if now.is_some_and(|now| Arc::ptr_eq(now, &project)) {
                    for chat in waiting {
                        main.open(What::Chat(chat), window, cx);
                    }
                }
            })
        })
        .detach_and_log_err(cx);
    }

    /// Shows the search of the whole project, for the next text.
    pub(super) fn search(&self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(open) = &self.open {
            // It is the last panel that is mounted above.
            self.sidebar.update(cx, |sidebar, cx| sidebar.show(3, cx));
            open.search
                .update(cx, |search, cx| search.focus(window, cx));
        }
    }

    /// The tabs go along with a file or folder that has another place now.
    fn file_moved(&mut self, moved: &Moved, window: &mut Window, cx: &mut Context<Self>) {
        let is_old =
            |what: &What| matches!(what, What::File(path) if path.starts_with(&moved.from));
        let sides = self.sides.read(cx);
        let in_use = sides.in_use();
        let open_on = |side| {
            let all = sides.tabs(side).read(cx).all();
            let old = all.filter(|what| is_old(what)).cloned();
            old.collect::<Vec<_>>()
        };
        let open = [Side::Left, Side::Right].map(|side| (side, open_on(side)));
        self.close_all(is_old, window, cx);
        let Some(to) = &moved.to else {
            return;
        };
        for (side, files) in open {
            self.use_side(side, cx);
            for new in files.iter().filter_map(|what| what.moved(&moved.from, to)) {
                self.open_another(new, window, cx);
            }
        }
        self.use_side(in_use, cx);
    }

    fn use_side(&self, side: Side, cx: &mut Context<Self>) {
        self.sides.update(cx, |sides, cx| sides.use_side(side, cx));
    }

    /// Goes to the tab with this, or opens one.
    pub(super) fn open(&mut self, what: What, window: &mut Window, cx: &mut Context<Self>) {
        let what = self.in_its_file(what);
        // Another terminal is wanted, not one that may be busy.
        let is_open = !matches!(what, What::Terminal(_))
            && self
                .sides
                .update(cx, |sides, cx| sides.show(&what, window, cx));
        if !is_open {
            self.open_another(what, window, cx);
        }
    }

    /// A chat that is in a file is shown there.
    fn in_its_file(&self, what: What) -> What {
        let state = &self.shared.app.state;
        let What::Chat(id) = what else {
            return what;
        };
        let Some(file) = state.now().inline_chats.remove(&id) else {
            return what;
        };
        state.change(|state| state.show_inline_chat = Some(id));
        What::File(file)
    }

    /// Opens a tab, even when there is one with the same thing.
    pub(super) fn open_another(&mut self, what: What, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(tab) = self.make(&what, window, cx) {
            if matches!(what, What::Terminal(_)) {
                let bottom = self.bottom.show(cx);
                bottom.update(cx, |tabs, cx| tabs.add(what, tab, window, cx));
            } else {
                self.sides
                    .update(cx, |sides, cx| sides.add(what, tab, window, cx));
            }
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

    pub(super) fn follow_window(window: &mut Window, cx: &mut Context<Self>) -> [Subscription; 3] {
        [
            cx.observe_window_appearance(window, Self::look),
            cx.observe_window_bounds(window, Self::moved),
            cx.observe_window_activation(window, Self::note_whether_in_front),
        ]
    }

    /// Notifications are mostly for a user who looks at another app.
    pub(super) fn note_whether_in_front(&mut self, window: &mut Window, _: &mut Context<Self>) {
        let is_in_front = window.is_window_active();
        let state = &self.shared.app.state;
        state.change(|state| state.is_in_front = is_in_front);
    }

    /// Goes to the chat of a notification that the user clicked.
    pub(super) fn open_clicked(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(chat) = self.shared.state.read(cx).show_chat else {
            return;
        };
        self.shared.app.state.change(|state| state.show_chat = None);
        cx.activate(true);
        window.activate_window();
        // It may be of a project that is no longer open.
        let open = self.open.as_ref();
        if open.is_some_and(|open| open.chats.read(cx).has(chat)) {
            self.open(What::Chat(chat), window, cx);
        }
    }

    /// Shows the last run of a chat, beside it when there are two sides.
    pub(super) fn show_run(&mut self, id: ChatId, window: &mut Window, cx: &mut Context<Self>) {
        let state = &self.shared.app.state;
        state.change(|state| state.show_run = Some(id));
        self.sides
            .update(cx, |sides, cx| sides.keep_visible(&What::Chat(id), cx));
        self.open(What::Runs, window, cx);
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
        self.sides.update(cx, |sides, cx| {
            sides.add(What::Chat(id), Rc::new(chat), window, cx);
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
