//! The changes of the selected repository, and what can be done with them.
//!
//! Each repository has one of these, also while another one is selected. So its message stays, and what Git does there goes on.
//! `orders.rs` has what the buttons do, `branches.rs` the dialog with the branches, and `view.rs` and `files.rs` draw the rest.

mod branches;
mod files;
mod orders;
mod view;

use std::{path::PathBuf, sync::Arc};

use gpui_kit::{
    component::input::{InputEvent, TextareaState},
    *,
};
use rusty_app::{
    git::{List, ListedFile, Repository, Standing},
    projects::Project,
};

use crate::{shared::Shared, sidebar::OpenTab};

/// See the module.
pub struct Work {
    repository: PathBuf,
    project: Arc<Project>,
    shared: Shared,
    /// For the next commit.
    message: Entity<TextareaState>,
    standing: Option<Standing>,
    lines: Vec<Line>,
    /// What Git does now, for the user.
    works: Option<&'static str>,
    /// Why the last thing did not work.
    problem: Option<String>,
    _follows: [Subscription; 2],
}

/// A line of the lists.
#[derive(Clone)]
enum Line {
    /// Over a list, with the number of files in it.
    Heading(List, usize),
    File(ListedFile),
}

/// The user wants to see the lines of a file, or the file.
impl EventEmitter<OpenTab> for Work {}

impl Work {
    pub fn new(
        repository: PathBuf,
        project: Arc<Project>,
        shared: Shared,
        found: &Entity<Vec<Repository>>,
        (window, cx): (&mut Window, &mut Context<Self>),
    ) -> Self {
        let message = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(2, 8)
                .placeholder("What did you change?")
        });
        let follows = [
            cx.observe(found, |work, found, cx| work.follow(&found, cx)),
            cx.subscribe_in(&message, window, |work, _, event, window, cx| match event {
                InputEvent::PressEnter {
                    secondary: true, ..
                } => work.commit(window, cx),
                InputEvent::Change => cx.notify(),
                _ => {}
            }),
        ];
        let mut work = Self {
            repository,
            project,
            shared,
            message,
            standing: None,
            lines: Vec::new(),
            works: None,
            problem: None,
            _follows: follows,
        };
        work.follow(found, cx);
        work
    }

    /// Takes over how the repository is now.
    fn follow(&mut self, found: &Entity<Vec<Repository>>, cx: &mut Context<Self>) {
        let mut all = found.read(cx).iter();
        let repository = all.find(|one| one.folder == self.repository);
        let standing = repository.and_then(|one| one.standing.clone()?.ok());
        if standing == self.standing {
            return;
        }
        self.lines = standing.as_ref().map(lines).unwrap_or_default();
        self.standing = standing;
        cx.notify();
    }

    fn files(&self, wanted: impl Fn(List) -> bool) -> Vec<ListedFile> {
        let files = self.standing.iter().flat_map(|standing| &*standing.files);
        files.filter(|file| wanted(file.list)).cloned().collect()
    }

    /// The current branch, or commit.
    fn head(&self) -> &str {
        self.standing
            .as_ref()
            .map_or("", |standing| standing.head.label())
    }

    fn message(&self, cx: &App) -> String {
        self.message.read(cx).value().trim().to_owned()
    }
}

/// The files with a heading over each list. They are sorted by list.
fn lines(standing: &Standing) -> Vec<Line> {
    let lists = standing.files.chunk_by(|one, next| one.list == next.list);
    let lines = lists.flat_map(|files| {
        let heading = Line::Heading(files[0].list, files.len());
        [heading]
            .into_iter()
            .chain(files.iter().cloned().map(Line::File))
    });
    lines.collect()
}
