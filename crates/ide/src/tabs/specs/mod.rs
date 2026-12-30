//! The specs of a project: what is about to change, what the project can do now, and what was changed before.
//!
//! `tab.rs` says what this is as a tab, and `view.rs` draws it: with `list.rs` for everything there is, `entry.rs` for the selected
//! one, and `tasks.rs` for its tasks. `new_change.rs` is the form for a new change.
//!
//! # State it owns
//! What is shown. The [files](rusty_app::specs) are read again whenever one of them changes, whoever does it.
//!
//! The agent writes the documents. A button begins a chat with the skill and a message, and the user sends it.

mod entry;
mod list;
mod new_change;
mod tab;
mod tasks;
mod view;

use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use gpui_kit::{
    component::{text::TextViewState, WindowExt as _},
    *,
};
use rusty_app::{
    git::{Head, Repository},
    projects::{watch_files::next_change, Project},
    specs::{Document, Entry, Specs, Step, Task},
};

use self::new_change::{Begun, NewChangeForm};
use crate::shared::{follow, path_in, Shared};

/// See the module.
pub struct SpecsTab {
    project: Arc<Project>,
    shared: Shared,
    repositories: Entity<Vec<Repository>>,
    /// The repository whose specs are shown, or the folder around several.
    place: PathBuf,
    /// Whether the user chose it.
    is_picked: bool,
    /// `None` until they are read. The error is for the user.
    entries: Option<Result<Vec<Entry>, String>>,
    /// The folder of the selected entry.
    selected: Option<PathBuf>,
    /// The name of the document that the user wants to see, if the entry has it.
    wanted: String,
    shown: Option<Shown>,
    /// Reads all of it, as long as the tab is open.
    reads: gpui_kit::Task<()>,
    _follows: Subscription,
}

/// A document that was read.
struct Shown {
    file: PathBuf,
    text: Result<String, String>,
    form: Form,
}

/// How a document is shown.
enum Form {
    Text(Entity<TextViewState>),
    /// They can be ticked. The open one shows what to do.
    Tasks {
        tasks: Vec<Task>,
        open: Option<(usize, Entity<TextViewState>)>,
    },
}

/// What the user wants to do now. The tab opens nothing itself.
pub enum Wanted {
    Edit(PathBuf),
    /// Talk to the agent, with this skill and message.
    Chat {
        skill: &'static str,
        message: String,
    },
}

impl EventEmitter<Wanted> for SpecsTab {}

impl SpecsTab {
    pub fn new(project: &Arc<Project>, shared: Shared, cx: &mut Context<Self>) -> Self {
        let repositories = follow(project.repositories().changes(), cx);
        let mut tab = Self {
            _follows: cx.observe(&repositories, |tab, _, cx| tab.look_for_place(cx)),
            project: project.clone(),
            shared,
            repositories,
            place: project.folder().into(),
            is_picked: false,
            entries: None,
            selected: None,
            wanted: String::new(),
            shown: None,
            reads: gpui_kit::Task::ready(()),
        };
        tab.place = tab.best_place(cx);
        tab.read(cx);
        tab
    }

    /// The folder of the project, and its repositories.
    fn places(&self, cx: &App) -> Vec<PathBuf> {
        let project = self.project.folder();
        let all = self.repositories.read(cx).iter().map(|one| &one.folder);
        let others = all.filter(|folder| *folder != project).cloned();
        std::iter::once(project.into()).chain(others).collect()
    }

    /// The selected repository if it has specs, or another place that has some.
    fn best_place(&self, cx: &App) -> PathBuf {
        let selected = self.shared.state.read(cx).repository.clone();
        let places: Vec<_> = selected.into_iter().chain(self.places(cx)).collect();
        let with_specs = places.iter().find(|place| Specs::has_some(place));
        with_specs.unwrap_or(&places[0]).clone()
    }

    /// The repositories are found a little after the project is opened.
    fn look_for_place(&mut self, cx: &mut Context<Self>) {
        let has_some = matches!(&self.entries, Some(Ok(entries)) if !entries.is_empty());
        let best = self.best_place(cx);
        if !self.is_picked && !has_some && best != self.place {
            self.go_to(best, cx);
        }
        cx.notify();
    }

    fn pick_place(&mut self, place: PathBuf, cx: &mut Context<Self>) {
        self.is_picked = true;
        self.go_to(place, cx);
    }

    fn go_to(&mut self, place: PathBuf, cx: &mut Context<Self>) {
        self.place = place;
        self.entries = None;
        self.selected = None;
        self.shown = None;
        self.read(cx);
    }

    /// Reads everything now, and again after every change of the files.
    fn read(&mut self, cx: &mut Context<Self>) {
        let (project, place) = (self.project.clone(), self.place.clone());
        let mut disk = project.disk();
        self.reads = cx.spawn(async move |tab, cx| loop {
            let entries = project.specs().read(place.clone()).await;
            let document = tab.update(cx, |tab, cx| tab.show_entries(entries, cx));
            let Ok(document) = document else {
                return;
            };
            if let Some(document) = document {
                let text = project.specs().text(document.file.clone()).await;
                let shown = tab.update(cx, |tab, cx| tab.show_text(&document, text, cx));
                if shown.is_err() {
                    return;
                }
            }
            loop {
                match next_change(&mut disk).await {
                    Ok(changed) if Specs::may_differ(&place, &changed) => break,
                    Ok(_) => {}
                    Err(_) => return,
                }
            }
        });
        cx.notify();
    }

    /// Says which document to read then.
    fn show_entries(
        &mut self,
        entries: Result<Vec<Entry>, String>,
        cx: &mut Context<Self>,
    ) -> Option<Document> {
        self.entries = Some(entries);
        if self.entry().is_none() {
            // It was moved, or this is the beginning. What is being worked on is the most interesting.
            let all = self.all();
            let first = all.iter().find(|one| one.change().is_some());
            self.selected = first.or(all.first()).map(|one| one.folder.clone());
        }
        cx.notify();
        self.document().cloned()
    }

    fn show_text(
        &mut self,
        document: &Document,
        text: Result<String, String>,
        cx: &mut Context<Self>,
    ) {
        let is_shown = |shown: &Shown| shown.file == document.file && shown.text == text;
        if self.shown.as_ref().is_some_and(is_shown) {
            return;
        }
        let readable = text.as_ref().map_or("", String::as_str);
        let form = if document.has_tasks() {
            let tasks = Task::read(readable);
            Form::Tasks { tasks, open: None }
        } else {
            Form::Text(cx.new(|cx| TextViewState::markdown(readable, cx)))
        };
        self.shown = Some(Shown {
            file: document.file.clone(),
            text,
            form,
        });
        cx.notify();
    }

    fn all(&self) -> &[Entry] {
        match &self.entries {
            Some(Ok(entries)) => entries,
            _ => &[],
        }
    }

    /// The selected one.
    fn entry(&self) -> Option<&Entry> {
        let selected = self.selected.as_ref()?;
        self.all().iter().find(|one| one.folder == *selected)
    }

    /// The one the user wants to see, or the first.
    fn document(&self) -> Option<&Document> {
        let documents = &self.entry()?.documents;
        let wanted = documents.iter().find(|one| one.name == self.wanted);
        wanted.or(documents.first())
    }

    fn select(&mut self, folder: PathBuf, cx: &mut Context<Self>) {
        self.selected = Some(folder);
        self.read(cx);
    }

    fn see(&mut self, document: String, cx: &mut Context<Self>) {
        self.wanted = document;
        self.read(cx);
    }

    /// `None` for a folder that only holds repositories.
    fn repository<'a>(&self, cx: &'a App) -> Option<&'a Repository> {
        let mut all = self.repositories.read(cx).iter();
        all.find(|one| one.folder == self.place)
    }

    /// The branch that is checked out here, if there is one.
    fn branch(&self, cx: &App) -> Option<String> {
        let standing = self.repository(cx)?.standing.as_ref()?;
        match &standing.as_ref().ok()?.head {
            Head::Branch(name) => Some(name.clone()),
            Head::Commit(_) => None,
        }
    }

    fn take(&self, step: Step, folder: &Path, cx: &mut Context<Self>) {
        // The agent works in the folder of the project.
        let folder = path_in(self.project.folder(), folder);
        cx.emit(Wanted::Chat {
            skill: Step::SKILL,
            message: step.message(&folder),
        });
    }

    fn want_new(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let on_branch = self.repository(cx).map(|_| true);
        let (specs, place) = (self.project.specs().clone(), self.place.clone());
        let form = cx.new(|cx| NewChangeForm::new(specs, place, on_branch, window, cx));
        let begun = cx.subscribe_in(&form, window, |tab, _, begun: &Begun, window, cx| {
            window.close_dialog(cx);
            tab.wanted.clear();
            tab.select(begun.0.clone(), cx);
        });
        // It lives as long as the form.
        begun.detach();
        window.open_dialog(cx, move |dialog, _, _| {
            dialog.title("New change").w(px(520.)).child(form.clone())
        });
    }
}
