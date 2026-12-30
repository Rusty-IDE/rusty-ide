//! How good the code of a repository is: its score, where it is worst, and what to do about it.
//!
//! `tab.rs` says what this is as a tab, and `view.rs` draws it: with `summary.rs` for the score of everything, `files.rs` and
//! `groups.rs` for the lists, `map.rs` for all files at once, `past.rs` for the score over time, `details.rs` for the selected file, and `parts.rs` for what these share.
//!
//! # State it owns
//! What is shown of it. The scores come from the [analysis](rusty_app::analysis), which goes on without this tab, and the
//! repository is the one that is selected for the whole app.

mod details;
mod files;
mod groups;
mod map;
mod parts;
mod past;
mod summary;
mod tab;
mod view;

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::Arc,
};

use gpui_kit::{
    component::input::{InputEvent, InputState},
    *,
};
use rusty_app::{
    analysis::{
        ask_to_fix, skill_to_fix, AnalysedFile, Done, Filter, Health, Past, ScorePast, ANALYSIS,
        PAST,
    },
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
    pasts: Entity<BTreeMap<PathBuf, Arc<Past>>>,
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
    /// The folder that fills the map. An empty one is the whole repository.
    map_folder: String,
    /// The space for the map. It is known after it was drawn once.
    map_size: Size<Pixels>,
    /// The commit with which the files are compared. `None` for the usual one.
    since: Option<String>,
    /// The last repository whose past was looked at.
    looks_back: Option<PathBuf>,
    _follows: [Subscription; 5],
}

/// What the list shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum List {
    Files,
    Issues,
    Folders,
    Map,
    OverTime,
}

/// What the user wants to do now. The tab opens nothing itself.
pub enum Wanted {
    See(PlaceInFile),
    /// Let the agent improve something with this skill and message.
    Improve {
        skill: &'static str,
        message: String,
    },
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
        let pasts = follow(project.pasts().changes(), cx);
        let processes = follow(shared.app.processes.shown(), cx);
        let text = cx.new(|cx| InputState::new(window, cx).placeholder("Find a file"));
        let follows = [
            cx.observe(&analyses, |tab, _, cx| tab.refresh(cx)),
            cx.observe(&shared.state, |tab, _, cx| tab.refresh(cx)),
            cx.observe(&pasts, |_, _, cx| cx.notify()),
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
            pasts,
            processes,
            repository: None,
            health: None,
            list: List::Files,
            filter: Filter::default(),
            text,
            selected: None,
            map_folder: String::new(),
            map_size: Size::default(),
            since: None,
            looks_back: None,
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
            self.map_folder.clear();
            self.since = None;
        }
        let all = self.analyses.read(cx);
        let analysis = repository.as_ref().and_then(|one| all.get(one)).cloned();
        let shown = self.health.as_ref().map(Health::analysis);
        if shown.map(Arc::as_ptr) != analysis.as_ref().map(Arc::as_ptr) {
            self.health = analysis.map(Health::of);
        }
        self.repository = repository;
        if self.list == List::OverTime {
            self.look_back(cx);
        }
        cx.notify();
    }

    fn show(&mut self, list: List, cx: &mut Context<Self>) {
        self.list = list;
        if list == List::OverTime {
            self.look_back(cx);
        }
        cx.notify();
    }

    /// Gives scores to the commits that have none yet.
    fn look_back(&mut self, cx: &App) {
        let works = self
            .process(PAST, cx)
            .is_some_and(|one| one.state.goes_on());
        let Some(repository) = self.repository.clone() else {
            return;
        };
        if works && self.looks_back.as_ref() == Some(&repository) {
            return;
        }
        self.looks_back = Some(repository.clone());
        self.shared.app.processes.start(Arc::new(ScorePast {
            project: self.project.clone(),
            repository,
        }));
    }

    fn pick_repository(&self, folder: PathBuf) {
        let state = &self.shared.app.state;
        state.change(|state| state.repository = Some(folder));
    }

    /// Shows only some of the files. The map can do that, too.
    fn show_only(&mut self, change: impl FnOnce(&mut Filter), cx: &mut Context<Self>) {
        change(&mut self.filter);
        if self.list != List::Map {
            self.list = List::Files;
        }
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
        self.process(ANALYSIS, cx)
    }

    fn process<'a>(&self, name: &str, cx: &'a App) -> Option<&'a Shown> {
        let mut all = self.processes.read(cx).iter();
        all.find(|one| one.name == name)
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
        let skill = skill_to_fix(file);
        cx.emit(Wanted::Improve { skill, message });
    }
}
