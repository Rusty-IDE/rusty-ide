//! A file that Git could not merge. The user decides about each conflict, and then it is solved.
//!
//! What fits together is shown once. A conflict has three columns: yours, the result, and theirs. `pick.rs` has the result,
//! `tab.rs` says what this is as a tab, and `view.rs` and `parts.rs` draw it.
//!
//! # State it owns
//! What the user picked. It is thrown away when the conflict itself becomes another one.

mod parts;
mod pick;
mod tab;
mod view;

use std::{collections::BTreeSet, sync::Arc};

use gpui_kit::*;
use rusty_app::{
    git::{joined, Conflict, List, ListedFile, Order, Part, Solution},
    projects::Project,
};

use crate::{
    orders::{Done, Orders},
    shared::Shared,
    sidebar::OpenTab,
};

use self::pick::{Pick, Source};

use super::{difference::FileInGit, What};

/// See the module.
pub struct ConflictTab {
    file: FileInGit,
    project: Arc<Project>,
    /// `None` until it is read, and inside of it when it is solved. The error is for the user.
    conflict: Option<Result<Option<Conflict>, String>>,
    /// One for each part. Those that fit need none.
    picks: Vec<Option<Pick>>,
    /// The long parts that are shown completely.
    unfolded: BTreeSet<usize>,
    list: ListState,
    orders: Entity<Orders>,
    /// Reads the conflict, as long as the tab is open.
    _follows: Task<()>,
    _orders: [Subscription; 2],
}

/// The user goes on with another file.
impl EventEmitter<OpenTab> for ConflictTab {}

impl ConflictTab {
    pub fn new(
        file: FileInGit,
        project: &Arc<Project>,
        shared: Shared,
        cx: &mut Context<Self>,
    ) -> Self {
        let repository = file.repository.clone();
        let orders = cx.new(|_| Orders::new(repository, project.clone(), shared));
        Self {
            _follows: Self::follow(&file, project, cx),
            file,
            project: project.clone(),
            conflict: None,
            picks: Vec::new(),
            unfolded: BTreeSet::new(),
            list: ListState::new(0, ListAlignment::Top, px(400.)),
            _orders: [
                cx.observe(&orders, |_, _, cx| cx.notify()),
                cx.subscribe(&orders, |tab, _, _: &Done, cx| tab.show(Ok(None), cx)),
            ],
            orders,
        }
    }

    fn follow(file: &FileInGit, project: &Arc<Project>, cx: &Context<Self>) -> Task<()> {
        let (file, project) = (file.clone(), project.clone());
        let mut looks = project.repositories().looks_at(&file.repository);
        cx.spawn(async move |tab, cx| loop {
            let found = project.git().conflict(&file.repository, &file.path).await;
            if tab.update(cx, |tab, cx| tab.show(found, cx)).is_err() {
                return;
            }
            if looks.next().await.is_none() {
                return;
            }
        })
    }

    fn show(&mut self, found: Result<Option<Conflict>, String>, cx: &mut Context<Self>) {
        let found = Some(found);
        if found == self.conflict {
            return;
        }
        let is_same = self.parts() == parts(found.as_ref());
        self.conflict = found;
        if !is_same {
            let count = self.parts().len();
            self.picks = (0..count).map(|_| None).collect();
            self.unfolded.clear();
            self.list.reset(count);
        }
        cx.notify();
    }

    fn parts(&self) -> &[Part] {
        parts(self.conflict.as_ref())
    }

    fn pick(&mut self, place: usize, source: Source, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(Part::Differs { yours, theirs }) = self.parts().get(place) {
            let pick = Pick::new(source, (yours, theirs), window, cx);
            self.picks[place] = Some(pick);
            cx.notify();
        }
    }

    /// For all conflicts about which the user has not decided yet.
    fn pick_all(&mut self, source: Source, window: &mut Window, cx: &mut Context<Self>) {
        for place in self.undecided() {
            self.pick(place, source, window, cx);
        }
    }

    fn undecided(&self) -> Vec<usize> {
        let parts = self.parts().iter().zip(&self.picks).enumerate();
        let open = parts
            .filter(|(_, (part, pick))| matches!(part, Part::Differs { .. }) && pick.is_none());
        open.map(|(place, _)| place).collect()
    }

    /// Writes what the user picked into the file.
    fn solve(&self, cx: &mut Context<Self>) {
        let texts = self.parts().iter().zip(&self.picks);
        let texts = texts.map(|(part, pick)| match (part, pick) {
            (Part::Fits(text), _) => text.clone(),
            (Part::Differs { .. }, pick) => {
                pick.as_ref().map(|pick| pick.text(cx)).unwrap_or_default()
            }
        });
        let texts: Vec<_> = texts.collect();
        let text = joined(texts.iter().map(String::as_str));
        self.solve_with(Solution::Text(text), cx);
    }

    fn solve_with(&self, solution: Solution, cx: &mut Context<Self>) {
        let path = self.file.path.clone();
        self.give(Order::Solve { path, solution }, cx);
    }

    /// The file is good as it is on the disk.
    fn keep(&self, cx: &mut Context<Self>) {
        let listed = self.conflicts().into_iter();
        let file = listed.filter(|one| one.path == self.file.path).collect();
        self.give(Order::Stage(file), cx);
    }

    fn give(&self, order: Order, cx: &mut Context<Self>) {
        self.orders
            .update(cx, |orders, cx| orders.give("Solving…", order, cx));
    }

    fn is_busy(&self, cx: &App) -> bool {
        self.orders.read(cx).are_busy()
    }

    /// All files of the repository that have one.
    fn conflicts(&self) -> Vec<ListedFile> {
        let all = self.project.repositories().now();
        let repository = all
            .into_iter()
            .find(|one| one.folder == self.file.repository);
        let standing = repository.and_then(|one| one.standing?.ok());
        let files = standing.iter().flat_map(|standing| &*standing.files);
        let conflicts = files.filter(|file| file.list == List::Conflicts);
        conflicts.cloned().collect()
    }

    /// Another file that has to be solved.
    fn next(&self) -> Option<What> {
        let mut conflicts = self.conflicts().into_iter();
        let next = conflicts.find(|one| one.path != self.file.path)?;
        Some(What::Conflict(FileInGit {
            path: next.path,
            ..self.file.clone()
        }))
    }
}

/// None when a side has to be taken as a whole.
fn parts(conflict: Option<&Result<Option<Conflict>, String>>) -> &[Part] {
    match conflict {
        Some(Ok(Some(conflict))) => conflict.parts.as_deref().unwrap_or_default(),
        _ => &[],
    }
}
