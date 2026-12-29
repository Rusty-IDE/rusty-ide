//! What is different in a file of a Git repository, line by line.
//!
//! `tab.rs` says what this is as a tab, and `view.rs` draws it.
//!
//! # State it owns
//! The lines it shows. It reads them again whenever someone looked at the repository, because a file can change without any change
//! in the lists.

mod tab;
mod view;

use std::{path::PathBuf, sync::Arc};

use gpui_kit::*;
use rusty_app::{
    git::{List, ListedFile, Standing},
    projects::Project,
};

use crate::{lines::Lines, sidebar::OpenTab};

/// A file as it is in one of the lists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileInGit {
    pub repository: PathBuf,
    pub list: List,
    /// From the folder of the repository.
    pub path: String,
}

/// See the module.
pub struct Difference {
    file: FileInGit,
    /// What Git wrote down about the file. The error is for the user.
    patch: Option<Result<String, String>>,
    lines: Lines,
    /// Reads the lines, as long as the tab is open.
    _follows: Task<()>,
}

/// The user wants to edit the file.
impl EventEmitter<OpenTab> for Difference {}

impl Difference {
    pub fn new(file: FileInGit, project: &Arc<Project>, cx: &mut Context<Self>) -> Self {
        Self {
            _follows: Self::follow(&file, project, cx),
            file,
            patch: None,
            lines: Lines::new(cx),
        }
    }

    fn follow(file: &FileInGit, project: &Arc<Project>, cx: &Context<Self>) -> Task<()> {
        let (file, project) = (file.clone(), project.clone());
        let mut looks = project.repositories().looks();
        cx.spawn(async move |tab, cx| loop {
            let seen = looks.borrow_and_update().get(&file.repository).copied();
            let patch = match find(&file, &project) {
                Some(listed) => project.git().lines(&file.repository, &listed).await,
                None => Ok(String::new()),
            };
            if tab.update(cx, |tab, cx| tab.show(patch, cx)).is_err() {
                return;
            }
            let is_new = looks.wait_for(|all| all.get(&file.repository).copied() != seen);
            if is_new.await.is_err() {
                return;
            }
        })
    }

    fn show(&mut self, patch: Result<String, String>, cx: &mut Context<Self>) {
        let patch = Some(patch);
        if patch == self.patch {
            return;
        }
        let text = patch.iter().flatten().filter(|text| !text.is_empty());
        let files = text.map(|text| (self.file.path.as_str(), text.as_str()));
        self.lines.show(files, cx);
        self.patch = patch;
        cx.notify();
    }

    fn turn(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.lines.turn(cx);
        cx.notify();
    }
}

/// The file as it is listed now. `None` when it is in another list, or like in the last commit.
fn find(file: &FileInGit, project: &Project) -> Option<ListedFile> {
    let all = project.repositories().now();
    let repository = all.iter().find(|one| one.folder == file.repository)?;
    let standing: &Standing = repository.standing.as_ref()?.as_ref().ok()?;
    let mut files = standing.files.iter();
    let is_it = |one: &&ListedFile| one.list == file.list && one.path == file.path;
    files.find(is_it).cloned()
}
