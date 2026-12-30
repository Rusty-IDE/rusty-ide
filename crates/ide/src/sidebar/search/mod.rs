//! Finds a text in all files of the project, and files by their name.
//!
//! # What it does
//! Searches while the user types. `rows.rs` makes one list of what was found, `panel.rs` says what it is as a panel, and
//! `view.rs` draws it.
//!
//! # State it owns
//! What the user looks for, and what was found. Both stay when another panel is shown.

mod panel;
mod rows;
mod view;

use std::{path::PathBuf, sync::Arc, time::Duration};

use gpui_kit::{
    component::input::{InputEvent, InputState},
    *,
};
use rusty_app::{
    projects::Project,
    search::{Results, Wanted},
    state::PlaceInFile,
};

use crate::{shared::Shared, sidebar::OpenTab, tabs::What};

use self::rows::{rows, Row};

/// The user may still be typing.
const UNTIL_IT_RESTS: Duration = Duration::from_millis(150);

/// One of the switches of [`Wanted`].
type Switch = fn(&mut Wanted) -> &mut bool;

/// See the module.
pub struct SearchPanel {
    shared: Shared,
    project: Arc<Project>,
    field: Entity<InputState>,
    /// What the list shows. The text in it is the last one that was searched.
    wanted: Wanted,
    found: Result<Results, String>,
    rows: Vec<Row>,
    /// The line of the list that Enter opens.
    at: usize,
    list: UniformListScrollHandle,
    /// Works on the answer. A new one ends the one before.
    searches: Option<Task<()>>,
    _follows: Subscription,
}

impl SearchPanel {
    pub fn new(
        shared: Shared,
        project: Arc<Project>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let field = cx.new(|cx| InputState::new(window, cx).placeholder("Search in all files"));
        Self {
            _follows: cx.subscribe(&field, |panel, _, event, cx| match event {
                InputEvent::Change => panel.search(cx),
                // What is shown while it searches is about an older text.
                InputEvent::PressEnter { .. } if panel.searches.is_none() => {
                    panel.open(panel.at, cx);
                }
                _ => {}
            }),
            shared,
            project,
            field,
            wanted: Wanted::default(),
            found: Ok(Results::default()),
            rows: Vec::new(),
            at: 0,
            list: UniformListScrollHandle::new(),
            searches: None,
        }
    }

    /// The user can type at once, in place of what is there.
    pub fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.field.update(cx, |field, cx| {
            field.focus(window, cx);
            field.select_all(window, cx);
        });
    }

    /// The user goes on typing afterwards.
    fn flip(&mut self, switch: Switch, window: &mut Window, cx: &mut Context<Self>) {
        let is_on = switch(&mut self.wanted);
        *is_on = !*is_on;
        self.field.update(cx, |field, cx| field.focus(window, cx));
        self.search(cx);
    }

    /// Searches again. What was found before is shown until then.
    fn search(&mut self, cx: &mut Context<Self>) {
        self.wanted.text = self.field.read(cx).value().to_string();
        cx.notify();
        if self.wanted.text.trim().is_empty() {
            self.searches = None;
            self.show(Ok(Results::default()));
            return;
        }
        let (search, wanted) = (self.project.search().clone(), self.wanted.clone());
        self.searches = Some(cx.spawn(async move |panel, cx| {
            cx.background_executor().timer(UNTIL_IT_RESTS).await;
            let found = search.find(&wanted).await;
            let shown = panel.update(cx, |panel, cx| {
                panel.searches = None;
                panel.show(found);
                cx.notify();
            });
            // The project was closed meanwhile.
            drop(shown);
        }));
    }

    fn show(&mut self, found: Result<Results, String>) {
        self.rows = found.as_ref().map(rows).unwrap_or_default();
        self.found = found;
        // The first line is a heading.
        self.at = 0;
        self.step(1);
    }

    /// Goes up or down to the next line that can be opened.
    fn step(&mut self, by: isize) {
        let mut at = self.at;
        while let Some(next) = at.checked_add_signed(by) {
            match self.rows.get(next) {
                None => return,
                Some(Row::Heading(_)) => at = next,
                Some(_) => {
                    self.at = next;
                    self.list.scroll_to_item(next, ScrollStrategy::Nearest);
                    return;
                }
            }
        }
    }

    fn open(&mut self, at: usize, cx: &mut Context<Self>) {
        let Some((path, line)) = self.rows.get(at).and_then(Row::place) else {
            return;
        };
        self.at = at;
        let path: PathBuf = self.project.folder().join(path);
        if let Some(line) = line {
            let place = PlaceInFile {
                path: path.clone(),
                line,
            };
            self.shared
                .app
                .state
                .change(|state| state.go_to = Some(place));
        }
        cx.emit(OpenTab(What::File(path)));
        cx.notify();
    }
}
