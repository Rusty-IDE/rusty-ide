//! How good the code of a repository is: its score, where it is worst, and what to do about it.
//!
//! `tab.rs` says what this is as a tab, and `view.rs` draws it: with `summary.rs` for the score of everything, `files.rs` and
//! `groups.rs` for the lists, `details.rs` for the selected file, and `parts.rs` for what these share.
//!
//! # State it owns
//! What is shown of it. The scores come from the [analysis](rusty_app::analysis), which goes on without this tab, and the
//! repository is the one that is selected for the whole app.

mod details;
mod files;
mod groups;
mod parts;
mod summary;
mod tab;
mod view;

use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use gpui_kit::{
    component::input::{InputEvent, InputState},
    *,
};
use rusty_app::{
    analysis::{ask_to_fix, AnalysedFile, Done, Filter, Health, ANALYSIS},
    processes::{Shown, State},
    projects::Project,
    state::PlaceInFile,
};

use crate::shared::{follow, Shared};

/// See the module.
pub struct HealthTab {
    project: Arc<Project>,
    shared: Shared,
    analyses: Entity<Done>,
    processes: Entity<Vec<Shown>>,
    /// The one that is shown.
    repository: Option<PathBuf>,
    /// `None` until it is analysed.
    health: Option<Health>,
    list: List,
    /// Which files are in the list.
    filter: Filter,
    text: Entity<InputState>,
    /// The path of the file that is shown beside the list.
    selected: Option<String>,
    _follows: [Subscription; 4],
}

/// What the list shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum List {
    Files,
    Issues,
    Folders,
}

/// What the user wants to do now. The tab opens nothing itself.
pub enum Wanted {
    See(PlaceInFile),
    /// Let the agent improve the code. This is the message for it.
    Improve(String),
}

impl EventEmitter<Wanted> for HealthTab {}

impl HealthTab {
    pub fn new(
        project: &Arc<Project>,
        shared: Shared,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let analyses = follow(project.analyses().changes(), cx);
        let processes = follow(shared.app.processes.shown(), cx);
        let text = cx.new(|cx| InputState::new(window, cx).placeholder("Find a file"));
        let follows = [
            cx.observe(&analyses, |tab, _, cx| tab.refresh(cx)),
            cx.observe(&shared.state, |tab, _, cx| tab.refresh(cx)),
            cx.observe(&processes, |_, _, cx| cx.notify()),
            cx.subscribe(&text, |tab, text, event, cx| {
                if matches!(event, InputEvent::Change) {
                    tab.filter.text = text.read(cx).value().to_string();
                    cx.notify();
                }
            }),
        ];
        let mut tab = Self {
            project: project.clone(),
            shared,
            analyses,
            processes,
            repository: None,
            health: None,
            list: List::Files,
            filter: Filter::default(),
            text,
            selected: None,
            _follows: follows,
        };
        tab.refresh(cx);
        tab
    }

    /// Shows the selected repository as the last analysis saw it.
    fn refresh(&mut self, cx: &mut Context<Self>) {
        let repository = self.shared.state.read(cx).repository.clone();
        if repository != self.repository {
            // They mean something else there.
            self.filter = Filter {
                text: self.filter.text.clone(),
                without_tests: self.filter.without_tests,
                ..Filter::default()
            };
            self.selected = None;
        }
        let all = self.analyses.read(cx);
        let analysis = repository.as_ref().and_then(|one| all.get(one)).cloned();
        let shown = self.health.as_ref().map(Health::analysis);
        if shown.map(Arc::as_ptr) != analysis.as_ref().map(Arc::as_ptr) {
            self.health = analysis.map(Health::of);
        }
        self.repository = repository;
        cx.notify();
    }

    fn pick_repository(&self, folder: PathBuf) {
        let state = &self.shared.app.state;
        state.change(|state| state.repository = Some(folder));
    }

    /// Shows only some of the files.
    fn show_only(&mut self, change: impl FnOnce(&mut Filter), cx: &mut Context<Self>) {
        change(&mut self.filter);
        self.list = List::Files;
        cx.notify();
    }

    fn select(&mut self, path: Option<String>, cx: &mut Context<Self>) {
        self.selected = path;
        cx.notify();
    }

    fn selected(&self) -> Option<&AnalysedFile> {
        let analysis = self.health.as_ref()?.analysis();
        analysis.file(self.selected.as_ref()?)
    }

    fn analyse_again(&mut self, _: &mut Window, _: &mut Context<Self>) {
        self.shared.app.processes.again(ANALYSIS);
    }

    /// How the analysis is. `None` before it was ever started.
    fn state<'a>(&self, cx: &'a App) -> Option<&'a Shown> {
        let mut all = self.processes.read(cx).iter();
        all.find(|one| one.name == ANALYSIS)
    }

    /// Why there is nothing to see.
    fn hint(&self, cx: &App) -> String {
        if self.repository.is_none() {
            return "There is no Git repository in this project. Only repositories are analysed."
                .into();
        }
        match self.state(cx).map(|one| &one.state) {
            None | Some(State::Working | State::Waiting) => "The code is being analysed…".into(),
            Some(State::Stopped) => "The analysis was stopped.".into(),
            Some(State::Failed(why)) => why.clone(),
            Some(State::Done) => {
                "This repository is not analysed. A worktree is, when you open it as the project."
                    .into()
            }
        }
    }

    /// Goes to a line of the selected file.
    fn see(&self, line: u32, cx: &mut Context<Self>) {
        if let Some((repository, path)) = self.repository.as_ref().zip(self.selected.as_ref()) {
            let path = repository.join(path);
            cx.emit(Wanted::See(PlaceInFile { path, line }));
        }
    }

    /// Lets the agent solve one issue of the selected file, or all of them.
    fn improve(&self, only: Option<&str>, cx: &mut Context<Self>) {
        let Some((repository, file)) = self.repository.as_ref().zip(self.selected()) else {
            return;
        };
        let path = repository.join(&file.path);
        // The agent works in the folder of the project.
        let path = path.strip_prefix(self.project.folder()).unwrap_or(&path);
        let message = ask_to_fix(file, Path::new(path), only);
        cx.emit(Wanted::Improve(message));
    }
}
