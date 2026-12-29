//! The frame around everything.
//!
//! # What it does
//! Draws the title bar, the rail with the pages (`rail.rs`), what went wrong (`notices.rs`) and the bar at the bottom. The
//! pages are `start_page.rs`, the open [`project`](crate::project) and the [`settings`](crate::settings). `place.rs` remembers
//! where the window was.
//!
//! # State it owns
//! The page that is shown, and the page of the open project. A project page stays while another one is shown, because its chats
//! would stop without it.

mod notices;
pub mod place;
mod rail;
mod start_page;

use std::{collections::HashSet, path::PathBuf, sync::Arc};

use gpui_kit::{
    component::{h_flex, status_bar::StatusBar, v_flex, ActiveTheme as _, TitleBar},
    *,
};
use rusty_app::{projects::Place, startup::Progress, RustyApp};

use crate::{
    project::ProjectPage,
    settings::SettingsPage,
    shared::{follow, Shared},
    theme,
};

/// See the module.
pub struct MainWindow {
    shared: Shared,
    place: Entity<Place>,
    /// How far the steps of the startup are.
    startup: Entity<Vec<Progress>>,
    /// The steps whose failure the user has put away.
    put_away: HashSet<&'static str>,
    page: Page,
    project: Option<Entity<ProjectPage>>,
    settings: Entity<SettingsPage>,
    /// Saves where the window is, a moment after it was moved.
    remembers: Task<()>,
    _subscriptions: Vec<Subscription>,
}

/// What the window shows.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    /// Folders to open.
    Start,
    Project,
    Settings,
}

impl MainWindow {
    /// Shows the app, and runs the steps of its startup.
    pub fn new(app: RustyApp, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let shared = Shared::new(app, cx);
        let place = follow(shared.app.projects.place(), cx);
        let startup = follow(shared.app.startup.progress(), cx);
        let settings = cx.new(|cx| SettingsPage::new(shared.clone(), cx));
        let subscriptions = vec![
            cx.observe_in(&place, window, Self::place_changed),
            cx.observe(&startup, |_, _, cx| cx.notify()),
            cx.observe(&shared.problems, |_, _, cx| cx.notify()),
            cx.observe_in(&shared.settings, window, |main, _, window, cx| {
                main.look(window, cx);
            }),
            cx.observe_window_appearance(window, |main, window, cx| main.look(window, cx)),
            cx.observe_window_bounds(window, |main, window, cx| {
                main.remembers = place::remember(main.shared.app.memory.clone(), window, cx);
            }),
        ];
        let mut main = Self {
            shared,
            place,
            startup,
            put_away: HashSet::new(),
            page: Page::Start,
            project: None,
            settings,
            remembers: Task::ready(()),
            _subscriptions: subscriptions,
        };
        main.look(window, cx);
        main.place_changed(main.place.clone(), window, cx);
        main.shared.app.startup.run();
        main
    }

    fn look(&self, window: &Window, cx: &mut Context<Self>) {
        let appearance = self.shared.settings.read(cx).appearance.clone();
        theme::apply(&appearance, window, cx);
    }

    fn show(&mut self, page: Page, cx: &mut Context<Self>) {
        self.page = page;
        cx.notify();
    }

    /// Another project is open. A folder that is only being opened changes nothing yet.
    fn place_changed(&mut self, _: Entity<Place>, window: &mut Window, cx: &mut Context<Self>) {
        cx.notify();
        let Place::Project(project) = self.place.read(cx).clone() else {
            return;
        };
        let shown = self.project.as_ref().map(|page| page.read(cx).project());
        if !shown.is_some_and(|shown| Arc::ptr_eq(shown, &project)) {
            let shared = self.shared.clone();
            self.project = Some(cx.new(|cx| ProjectPage::new(shared, project, window, cx)));
        }
        self.show(Page::Project, cx);
    }

    /// Lets the user pick a folder, and opens it.
    fn pick_folder(&mut self, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Open".into()),
        });
        cx.spawn(async move |main, cx| {
            if let Ok(Ok(Some(folders))) = picked.await {
                for folder in folders {
                    main.update(cx, |main, cx| main.open(folder, cx))?;
                }
            }
            anyhow::Ok(())
        })
        .detach_and_log_err(cx);
    }

    fn open(&mut self, folder: PathBuf, cx: &mut Context<Self>) {
        let shared = self.shared.clone();
        cx.spawn(async move |main, cx| {
            let opened = shared.app.projects.open(folder).await;
            main.update(cx, |main, cx| match opened {
                // It may have been open already.
                Ok(()) => main.show(Page::Project, cx),
                Err(why) => main.shared.tell(why, cx),
            })
        })
        .detach_and_log_err(cx);
    }

    fn draw_page(&self, cx: &mut Context<Self>) -> AnyElement {
        if let (Place::Opening(folder), Page::Start | Page::Project) =
            (self.place.read(cx), self.page)
        {
            return start_page::draw_opening(folder);
        }
        match (self.page, &self.project) {
            (Page::Settings, _) => self.settings.clone().into_any_element(),
            (Page::Project, Some(project)) => project.clone().into_any_element(),
            (Page::Start | Page::Project, _) => self.draw_start(cx),
        }
    }

    fn draw_title(&self, cx: &App) -> TitleBar {
        let project = self.project.as_ref();
        let name = project.map(|page| name_of(page.read(cx).project().folder()));
        let brand = h_flex()
            .gap_2()
            .text_sm()
            .child(theme::logo(cx).size(rems(1.25)))
            .child(div().font_weight(FontWeight::BOLD).child("Rusty"))
            .children(name.map(|name| {
                div()
                    .pl_2()
                    .text_color(cx.theme().muted_foreground)
                    .child(name)
            }));
        TitleBar::new().child(brand)
    }

    fn draw_status(&self, cx: &App) -> StatusBar {
        let project = self.project.as_ref();
        let folder = project.map(|page| page.read(cx).project().folder().display().to_string());
        StatusBar::new()
            .left(self.draw_progress(cx))
            .right(folder.unwrap_or_default())
    }
}

impl Render for MainWindow {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = v_flex()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .child(self.draw_notices(cx))
            .child(self.draw_page(cx));
        v_flex()
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(self.draw_title(cx))
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .items_stretch()
                    .child(self.draw_rail(cx))
                    .child(page),
            )
            .child(self.draw_status(cx))
    }
}

/// The last part of a path.
fn name_of(folder: &std::path::Path) -> String {
    let name = folder.file_name().unwrap_or(folder.as_os_str());
    name.to_string_lossy().into_owned()
}
