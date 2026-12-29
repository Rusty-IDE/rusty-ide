//! The frame around everything.
//!
//! # What it does
//! Draws the title bar, the rail (`rail.rs`), the [sidebar](crate::sidebar) beside the [tabs](crate::tabs), what went
//! wrong (`notices.rs`) and the
//! bar at the bottom with the work in the background (`processes.rs`). `open.rs` makes the tabs and panels, `leave.rs` asks before
//! something is lost, and `place.rs` remembers where the window was.
//!
//! # State it owns
//! The open project, and the two places in which everything else is shown.

mod leave;
mod notices;
mod open;
pub mod place;
mod processes;
mod rail;

use std::{collections::HashSet, sync::Arc};

use gpui_kit::{
    component::{
        h_flex,
        resizable::{h_resizable, resizable_panel},
        status_bar::StatusBar,
        v_flex, ActiveTheme as _, Sizable as _, TitleBar,
    },
    TestSupportExt as _, *,
};
use rusty_app::{
    chats::ChatId,
    processes::Shown,
    projects::{Place, Project},
    RustyApp,
};

use crate::{
    shared::{follow, name_of, Shared},
    sidebar::{chats::ChatList, OpenTab, Sidebar},
    tabs::{Duplicate, Tabs, What},
    theme, CloseTab,
};

/// See the module.
pub struct MainWindow {
    shared: Shared,
    place: Entity<Place>,
    tabs: Entity<Tabs>,
    sidebar: Entity<Sidebar>,
    open: Option<OpenProject>,
    /// The work in the background.
    processes: Entity<Vec<Shown>>,
    /// The processes whose failure the user has put away.
    put_away: HashSet<&'static str>,
    /// Saves where the window is, a moment after it was moved.
    remembers: Task<()>,
    _subscriptions: Vec<Subscription>,
}

struct OpenProject {
    project: Arc<Project>,
    /// Knows which chats are saved.
    chats: Entity<ChatList>,
}

impl MainWindow {
    /// Shows the app, and begins what is done at startup.
    pub fn new(app: RustyApp, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let shared = Shared::new(app, cx);
        let place = follow(shared.app.projects.place(), cx);
        let processes = follow(shared.app.processes.shown(), cx);
        let tabs = cx.new(|_| Tabs::default());
        let sidebar = cx.new(|_| Sidebar::new());
        let subscriptions = vec![
            cx.observe_in(&place, window, Self::place_changed),
            cx.observe(&processes, |_, _, cx| cx.notify()),
            cx.observe(&sidebar, |_, _, cx| cx.notify()),
            cx.subscribe_in(&sidebar, window, |main, _, wanted: &OpenTab, window, cx| {
                main.open(wanted.0.clone(), window, cx);
            }),
            cx.observe(&shared.problems, |_, _, cx| cx.notify()),
            cx.observe(&shared.state, |_, _, cx| cx.notify()),
            cx.subscribe_in(&tabs, window, |main, _, wanted: &Duplicate, window, cx| {
                main.open_another(wanted.0.clone(), window, cx);
            }),
            cx.observe_in(&shared.settings, window, |main, _, window, cx| {
                main.look(window, cx);
            }),
            cx.observe_window_appearance(window, |main, window, cx| main.look(window, cx)),
            cx.observe_window_bounds(window, Self::moved),
        ];
        let mut main = Self {
            shared,
            place,
            tabs,
            sidebar,
            open: None,
            processes,
            put_away: HashSet::new(),
            remembers: Task::ready(()),
            _subscriptions: subscriptions,
        };
        Self::ask_before_quitting(window, cx);
        main.look(window, cx);
        main.open(What::Projects, window, cx);
        main.place_changed(main.place.clone(), window, cx);
        main.shared.app.begin();
        main
    }

    fn moved(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.remembers = place::remember(self.shared.app.memory.clone(), window, cx);
    }

    fn look(&self, window: &Window, cx: &mut Context<Self>) {
        let appearance = self.shared.settings.read(cx).appearance.clone();
        theme::apply(&appearance, window, cx);
    }

    /// Another project is open. A folder that is only being opened changes nothing yet.
    fn place_changed(&mut self, _: Entity<Place>, window: &mut Window, cx: &mut Context<Self>) {
        let Place::Project(project) = self.place.read(cx).clone() else {
            return;
        };
        let before = self.open.as_ref().map(|open| &open.project);
        if before.is_some_and(|before| Arc::ptr_eq(before, &project)) {
            return;
        }
        let of_before = |what: &What| what.is_of_project() || *what == What::Projects;
        self.close_all(of_before, window, cx);
        self.mount_panels(project, window, cx);
        self.open(What::Chat(ChatId::new()), window, cx);
        cx.notify();
    }

    fn close_all(
        &self,
        these: impl Fn(&What) -> bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.tabs
            .update(cx, |tabs, cx| tabs.close_all(these, window, cx));
    }

    /// The project, and the selected repository in it.
    fn draw_title(&self, cx: &App) -> TitleBar {
        let muted = cx.theme().muted_foreground;
        let project = self.open.as_ref();
        let project = project.map(|open| name_of(open.project.folder()));
        let repository = self.shared.state.read(cx).repository.as_deref();
        let repository = repository.map(|folder| {
            let name = SharedString::from(name_of(folder));
            h_flex()
                .id("repository")
                .test_support()
                .aria_label(name.clone())
                .gap_1()
                .child(theme::git_icon().small().text_color(cx.theme().primary))
                .child(name)
        });
        let brand = h_flex()
            .gap_3()
            .text_sm()
            .text_color(muted)
            .child(theme::logo(cx).size(rems(1.25)))
            .child(
                div()
                    .font_weight(FontWeight::BOLD)
                    .text_color(cx.theme().foreground)
                    .child("Rusty"),
            )
            .children(project)
            .children(repository);
        TitleBar::new().child(brand)
    }

    /// The sidebar and the tabs, with an edge between them that can be dragged.
    fn draw_middle(&self, cx: &App) -> impl IntoElement {
        let sidebar = resizable_panel()
            .size(px(272.))
            .size_range(px(180.)..px(560.))
            .fixed()
            .visible(self.sidebar.read(cx).is_open())
            .child(self.sidebar.clone());
        h_resizable("middle")
            .child(sidebar)
            .child(resizable_panel().child(self.tabs.clone()))
    }

    fn draw_status(&self, cx: &App) -> StatusBar {
        let open = self.open.as_ref();
        let folder = open.map(|open| open.project.folder().display().to_string());
        StatusBar::new()
            .left(self.draw_processes(cx))
            .right(folder.unwrap_or_default())
    }
}

impl Render for MainWindow {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let middle = v_flex()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .child(self.draw_notices(cx))
            .child(div().flex_1().min_h_0().child(self.draw_middle(cx)));
        v_flex()
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .on_action(cx.listener(|main, _: &CloseTab, window, cx| {
                main.tabs
                    .update(cx, |tabs, cx| tabs.close_in_front(window, cx));
            }))
            .child(self.draw_title(cx))
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .items_stretch()
                    .child(self.draw_rail(cx))
                    .child(middle),
            )
            .child(self.draw_status(cx))
    }
}
