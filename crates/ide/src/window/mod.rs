//! The frame around everything.
//!
//! # What it does
//! Draws the title bar, the rail (`rail.rs`), the [sidebar](crate::sidebar) beside the [tabs](crate::tabs) on one side or two, what went
//! wrong (`notices.rs`) and the
//! bar at the bottom with the work in the background (`processes.rs`). `bottom.rs` is the place of the terminals. `open.rs` opens the tabs and panels, `make.rs` makes the tabs, `leave.rs` asks before
//! something is lost, and `place.rs` remembers where the window was. `usage.rs` tells what is left of a
//! subscription.
//!
//! # State it owns
//! The open project, and the two places in which everything else is shown.

mod bottom;
mod leave;
mod make;
mod notices;
mod open;
pub mod place;
mod processes;
mod rail;
mod usage;

use std::{collections::HashSet, sync::Arc};

use gpui_kit::{
    component::{
        h_flex,
        resizable::{h_resizable, resizable_panel, v_resizable},
        status_bar::StatusBar,
        v_flex, ActiveTheme as _, Sizable as _, TitleBar,
    },
    TestSupportExt as _, *,
};
use rusty_app::{
    chats::ChatId,
    git::Repository,
    processes::Shown,
    projects::{Place, Project},
    state::AppState,
    RustyApp,
};

use crate::{
    shared::{follow, name_of, Shared},
    sidebar::{chats::ChatList, OpenTab, Sidebar},
    tabs::{Duplicate, Sides, What},
    theme, CloseTab, MoveTab, OtherSide, ToggleTerminals,
};

use self::bottom::Bottom;

/// See the module.
pub struct MainWindow {
    shared: Shared,
    place: Entity<Place>,
    sides: Entity<Sides>,
    bottom: Bottom,
    sidebar: Entity<Sidebar>,
    open: Option<OpenProject>,
    /// The work in the background.
    processes: Entity<Vec<Shown>>,
    /// The processes whose failure the user has put away.
    put_away: HashSet<String>,
    /// Saves where the window is, a moment after it was moved.
    remembers: Task<()>,
    _subscriptions: Vec<Subscription>,
}

struct OpenProject {
    project: Arc<Project>,
    repositories: Entity<Vec<Repository>>,
    /// Knows which chats are saved.
    chats: Entity<ChatList>,
}

impl MainWindow {
    /// Shows the app, and begins what is done at startup.
    pub fn new(app: RustyApp, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let shared = Shared::new(app, cx);
        let place = follow(shared.app.projects.place(), cx);
        let processes = follow(shared.app.processes.shown(), cx);
        let sides = cx.new(|cx| Sides::new(shared.app.memory.clone(), window, cx));
        let bottom = Bottom::new(cx);
        let sidebar = cx.new(|_| Sidebar::new());
        let mut subscriptions = vec![
            cx.observe_in(&place, window, Self::place_changed),
            cx.observe(&processes, |_, _, cx| cx.notify()),
            cx.observe(&sidebar, |_, _, cx| cx.notify()),
            cx.subscribe_in(&sidebar, window, Self::open_wanted),
            cx.observe(&shared.problems, |_, _, cx| cx.notify()),
            cx.observe_in(&shared.state, window, Self::state_changed),
            cx.subscribe_in(&sides, window, Self::duplicate),
            cx.observe_in(&shared.settings, window, |main, _, window, cx| {
                main.look(window, cx)
            }),
            cx.observe_window_appearance(window, Self::look),
            cx.observe_window_bounds(window, Self::moved),
        ];
        subscriptions.extend(bottom.follow(window, cx));
        let mut main = Self {
            shared,
            place: place.clone(),
            sides,
            bottom,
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
        main.place_changed(place, window, cx);
        main.shared.app.begin();
        main
    }

    fn state_changed(
        &mut self,
        state: Entity<AppState>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if state.read(cx).show_provider.is_some() {
            self.open(What::Integrations, window, cx);
        }
        cx.notify();
    }

    fn open_wanted(
        &mut self,
        _: &Entity<Sidebar>,
        wanted: &OpenTab,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open(wanted.0.clone(), window, cx);
    }

    fn duplicate<T>(
        &mut self,
        _: &Entity<T>,
        wanted: &Duplicate,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_another(wanted.0.clone(), window, cx);
    }

    fn moved(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.remembers = place::remember(self.shared.app.memory.clone(), window, cx);
    }

    fn look(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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
        these: impl Fn(&What) -> bool + Copy,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let [left, right] = self.sides.read(cx).both().map(Entity::clone);
        for place in [&left, &right, self.bottom.tabs()] {
            place.update(cx, |tabs, cx| tabs.close_all(these, window, cx));
        }
    }

    fn selected_repository<'a>(&self, cx: &'a App) -> Option<&'a Repository> {
        let selected = self.shared.state.read(cx).repository.as_ref()?;
        let mut all = self.open.as_ref()?.repositories.read(cx).iter();
        all.find(|one| one.folder == *selected)
    }

    /// The project, and the selected repository in it with its branch.
    fn draw_title(&self, cx: &App) -> TitleBar {
        let muted = cx.theme().muted_foreground;
        let project = self.open.as_ref();
        let project = project.map(|open| name_of(open.project.folder()));
        let repository = self.selected_repository(cx).map(|repository| {
            let name = name_of(&repository.folder);
            let standing = repository.standing.iter().flatten().next();
            let name = match standing.map(|standing| standing.head.label()) {
                Some(branch) => SharedString::from(format!("{name} · {branch}")),
                None => name.into(),
            };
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
        let usage = h_flex().px_3().children(self.draw_usage(cx));
        TitleBar::new().child(brand).child(usage)
    }

    /// The sidebar, the tabs and the terminals below them, with an edge between them that can be dragged.
    fn draw_middle(&self, cx: &App) -> impl IntoElement {
        let sidebar = resizable_panel()
            .size(px(272.))
            .size_range(px(180.)..px(560.))
            .fixed()
            .visible(self.sidebar.read(cx).is_open())
            .child(self.sidebar.clone());
        let bottom = resizable_panel()
            .size(px(260.))
            .size_range(px(100.)..px(1200.))
            .fixed()
            .visible(self.bottom.is_open(cx))
            .child(self.bottom.tabs().clone());
        let tabs = v_resizable("tabs-and-bottom")
            .child(resizable_panel().child(self.sides.clone()))
            .child(bottom);
        h_resizable("middle")
            .child(sidebar)
            .child(resizable_panel().child(tabs))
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
                main.sides
                    .update(cx, |sides, cx| sides.close_in_front(window, cx));
            }))
            .on_action(cx.listener(|main, _: &MoveTab, window, cx| {
                main.sides
                    .update(cx, |sides, cx| sides.move_in_front(window, cx));
            }))
            .on_action(cx.listener(|main, _: &OtherSide, window, cx| {
                main.sides.update(cx, |sides, cx| sides.switch(window, cx));
            }))
            .on_action(cx.listener(|main, _: &ToggleTerminals, window, cx| {
                main.toggle_terminals(window, cx);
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
