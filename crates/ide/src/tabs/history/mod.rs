//! The commits of a branch, and what each of them changed. The user can go back here.
//!
//! `tab.rs` says what this is as a tab. `commits.rs` draws the list, and `view.rs` the selected commit.
//!
//! # State it owns
//! The commits it shows, and the selected one. It reads them again whenever someone looked at the repository, so a commit from a
//! terminal appears by itself.

mod commits;
mod tab;
mod view;

use std::{path::PathBuf, sync::Arc};

use gpui_kit::*;
use rusty_app::{
    git::{Commit, Order, Undone},
    projects::Project,
};

use crate::{
    lines::Lines,
    orders::{Orders, Question},
    shared::Shared,
};

/// So many commits are read at first, and so many more whenever the user wants it.
const AT_ONCE: usize = 200;

/// The past of a repository.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Past {
    pub repository: PathBuf,
    /// `None` is what the repository is on. Only there the user can go back.
    pub branch: Option<String>,
}

/// See the module.
pub struct HistoryTab {
    past: Past,
    project: Arc<Project>,
    /// `None` until they are read. The error is for the user.
    commits: Option<Result<Vec<Commit>, String>>,
    /// How many are wanted.
    most: usize,
    /// The number of the selected commit.
    selected: Option<String>,
    /// Why its lines are not there.
    hint: Option<String>,
    lines: Lines,
    orders: Entity<Orders>,
    /// Reads the lines. Another commit ends it.
    reads: Task<()>,
    /// Reads the commits, as long as the tab is open.
    follows: Task<()>,
    _orders: Subscription,
}

impl HistoryTab {
    pub fn new(past: Past, project: &Arc<Project>, shared: Shared, cx: &mut Context<Self>) -> Self {
        let orders = cx.new(|_| Orders::new(past.repository.clone(), project.clone(), shared));
        let mut tab = Self {
            past,
            project: project.clone(),
            commits: None,
            most: AT_ONCE,
            selected: None,
            hint: None,
            lines: Lines::new(cx),
            reads: Task::ready(()),
            follows: Task::ready(()),
            _orders: cx.observe(&orders, |_, _, cx| cx.notify()),
            orders,
        };
        tab.follow(cx);
        tab
    }

    fn follow(&mut self, cx: &Context<Self>) {
        let (past, project, most) = (self.past.clone(), self.project.clone(), self.most);
        let mut looks = project.repositories().looks_at(&past.repository);
        self.follows = cx.spawn(async move |tab, cx| loop {
            let branch = past.branch.as_deref();
            let commits = project.git().commits(&past.repository, branch, most).await;
            if tab.update(cx, |tab, cx| tab.show(commits, cx)).is_err() {
                return;
            }
            if looks.next().await.is_none() {
                return;
            }
        });
    }

    fn show(&mut self, commits: Result<Vec<Commit>, String>, cx: &mut Context<Self>) {
        let commits = Some(commits);
        if commits == self.commits {
            return;
        }
        self.commits = commits;
        if self.commit().is_none() {
            // It is gone, or this is the beginning.
            match self.all().first().map(|first| first.id.clone()) {
                Some(first) => self.select(first, cx),
                None => self.selected = None,
            }
        }
        cx.notify();
    }

    fn all(&self) -> &[Commit] {
        match &self.commits {
            Some(Ok(commits)) => commits,
            _ => &[],
        }
    }

    /// The selected one.
    fn commit(&self) -> Option<&Commit> {
        let selected = self.selected.as_ref()?;
        self.all().iter().find(|one| one.id == *selected)
    }

    fn may_have_more(&self) -> bool {
        self.all().len() == self.most
    }

    fn read_more(&mut self, cx: &mut Context<Self>) {
        self.most += AT_ONCE;
        self.follow(cx);
    }

    fn select(&mut self, id: String, cx: &mut Context<Self>) {
        if self.selected.as_ref() == Some(&id) {
            return;
        }
        self.selected = Some(id.clone());
        self.hint = Some("Reading…".into());
        let (project, repository) = (self.project.clone(), self.past.repository.clone());
        self.reads = cx.spawn(async move |tab, cx| {
            let patch = project.git().commit(&repository, &id).await;
            let shown = tab.update(cx, |tab, cx| tab.show_lines(patch, cx));
            // The tab may be closed already.
            drop(shown);
        });
        cx.notify();
    }

    fn show_lines(&mut self, patch: Result<String, String>, cx: &mut Context<Self>) {
        self.hint = match &patch {
            Err(why) => Some(why.clone()),
            Ok(patch) if patch.is_empty() => Some("This commit changes no file.".into()),
            Ok(_) => None,
        };
        let patch = patch.iter().filter(|patch| !patch.is_empty());
        let patch = patch.map(|patch| ("This commit", patch.as_str()));
        self.lines.show(patch, cx);
        cx.notify();
    }

    fn turn(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.lines.turn(cx);
        cx.notify();
    }

    fn revert(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = self.selected.clone() {
            self.orders.update(cx, |orders, cx| {
                orders.change_files("Reverting…", Order::Revert(id), window, cx);
            });
        }
    }

    fn reset(&mut self, undone: Undone, window: &mut Window, cx: &mut Context<Self>) {
        let Some(commit) = self.commit() else {
            return;
        };
        let changes = match undone {
            Undone::Kept => "Their changes stay in the files, and are staged.",
            Undone::Dropped => {
                "Their changes are taken out of the files. What you have not committed stays."
            }
        };
        let is_pushed = self.all().first().is_some_and(|last| !last.is_only_here);
        let pushed = if is_pushed {
            " The other side has some of these commits already, so a push would be refused after this."
        } else {
            ""
        };
        let question = Question {
            title: format!("Go back to “{}”?", commit.title()),
            about: format!("All commits after it leave the branch. {changes}{pushed}"),
            yes: "Go back",
        };
        let commit = commit.id.clone();
        let reset = ("Going back…", Order::Reset { commit, undone });
        self.orders
            .update(cx, |orders, cx| orders.ask(question, reset, window, cx));
    }
}
