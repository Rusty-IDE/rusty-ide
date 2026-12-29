//! What the buttons do.

use gpui_kit::*;
use rusty_app::git::{Branch, List, ListedFile, Order};

use crate::orders::Question;

use super::Work;

impl Work {
    /// Commits what is staged. When nothing is, everything goes in, as the button says.
    pub(super) fn commit(&self, cx: &mut Context<Self>) {
        if !self.can_commit(cx) {
            return;
        }
        let commit = Order::Commit {
            message: self.message(cx),
            with: self.unstaged_to_commit(),
        };
        self.give("Committing…", commit, cx);
    }

    pub(super) fn can_commit(&self, cx: &App) -> bool {
        let Some(standing) = &self.standing else {
            return false;
        };
        let is_ready = standing.changed > 0 && standing.conflicts == 0;
        !self.is_busy(cx) && is_ready && !self.message(cx).is_empty()
    }

    /// The files that a commit takes along. None when the user has staged some.
    pub(super) fn unstaged_to_commit(&self) -> Vec<ListedFile> {
        if self.files(|list| list == List::Staged).is_empty() {
            self.files(|list| list != List::Conflicts)
        } else {
            Vec::new()
        }
    }

    pub(super) fn is_busy(&self, cx: &App) -> bool {
        self.orders.read(cx).are_busy()
    }

    pub(super) fn give(&self, what: &'static str, order: Order, cx: &mut Context<Self>) {
        self.orders
            .update(cx, |orders, cx| orders.give(what, order, cx));
    }

    pub(super) fn change_files(
        &self,
        what: &'static str,
        order: Order,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.orders.update(cx, |orders, cx| {
            orders.change_files(what, order, window, cx);
        });
    }

    fn ask(
        &self,
        question: Question,
        order: (&'static str, Order),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.orders
            .update(cx, |orders, cx| orders.ask(question, order, window, cx));
    }

    pub(super) fn rebase(&self, onto: &str, window: &mut Window, cx: &mut Context<Self>) {
        let question = Question {
            title: format!("Rebase {} onto {onto}?", self.head()),
            about: "Its commits are made anew on top of the others. Do not do this when somebody else has them already.".into(),
            yes: "Rebase",
        };
        self.ask(
            question,
            ("Rebasing…", Order::Rebase(onto.into())),
            window,
            cx,
        );
    }

    pub(super) fn delete_branch(
        &self,
        branch: Branch,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let question = Question {
            title: format!("Delete the branch {}?", branch.name),
            about: if branch.has_more {
                "It has commits that the current branch does not have. They are lost, unless another branch has them."
            } else {
                "The current branch has all its commits."
            }
            .into(),
            yes: "Delete",
        };
        self.ask(
            question,
            ("Deleting…", Order::Delete(branch.name)),
            window,
            cx,
        );
    }

    /// Makes everything as it was before what is unfinished.
    pub(super) fn give_up(&self, window: &mut Window, cx: &mut Context<Self>) {
        let question = Question {
            title: "Give up?".into(),
            about: "Everything is as it was before. The conflicts that you have solved are lost."
                .into(),
            yes: "Give up",
        };
        self.ask(question, ("Giving up…", Order::GiveUp), window, cx);
    }

    pub(super) fn want_to_discard(
        &self,
        files: Vec<ListedFile>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let what = match &files[..] {
            [one] => one.path.clone(),
            many => format!("{} files", many.len()),
        };
        let question = if files.iter().all(|file| file.list == List::New) {
            Question {
                title: format!("Delete {what}?"),
                about: "It goes to the Trash, where you can get it back.".into(),
                yes: "Delete",
            }
        } else {
            Question {
                title: format!("Discard the changes in {what}?"),
                about: "They are lost, and nobody can bring them back. What is staged stays."
                    .into(),
                yes: "Discard",
            }
        };
        self.ask(question, ("Discarding…", Order::Discard(files)), window, cx);
    }
}
