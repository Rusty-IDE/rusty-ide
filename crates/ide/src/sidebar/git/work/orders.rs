//! What the buttons do.

use gpui_kit::{component::WindowExt as _, *};
use rusty_app::git::{carry_out, Branch, List, ListedFile, Order};

use super::Work;

/// Asks before something is done.
struct Question {
    title: String,
    about: &'static str,
    yes: &'static str,
}

impl Work {
    /// Commits what is staged. When nothing is, everything goes in, as the button says.
    pub(super) fn commit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can_commit(cx) {
            return;
        }
        let commit = Order::Commit {
            message: self.message(cx),
            with: self.unstaged_to_commit(),
        };
        self.give("Committing…", commit, window, cx);
    }

    pub(super) fn can_commit(&self, cx: &App) -> bool {
        let Some(standing) = &self.standing else {
            return false;
        };
        let is_ready = standing.changed > 0 && standing.conflicts == 0;
        self.works.is_none() && is_ready && !self.message(cx).is_empty()
    }

    /// The files that a commit takes along. None when the user has staged some.
    pub(super) fn unstaged_to_commit(&self) -> Vec<ListedFile> {
        if self.files(|list| list == List::Staged).is_empty() {
            self.files(|list| list != List::Conflicts)
        } else {
            Vec::new()
        }
    }

    /// Does something that changes files. The agent does not expect that, so the user is asked while it works.
    pub(super) fn change_files(
        &mut self,
        what: &'static str,
        order: Order,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.shared.state.read(cx).working.is_empty() {
            self.give(what, order, window, cx);
            return;
        }
        let question = Question {
            title: "Do this while the agent works?".into(),
            about: "Files may change that it has read already.",
            yes: "Do it",
        };
        ask(question, (what, order), window, cx);
    }

    pub(super) fn rebase(&mut self, onto: &str, window: &mut Window, cx: &mut Context<Self>) {
        let question = Question {
            title: format!("Rebase {} onto {onto}?", self.head()),
            about: "Its commits are made anew on top of the others. Do not do this when somebody else has them already.",
            yes: "Rebase",
        };
        ask(
            question,
            ("Rebasing…", Order::Rebase(onto.into())),
            window,
            cx,
        );
    }

    pub(super) fn delete_branch(
        &mut self,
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
            },
            yes: "Delete",
        };
        ask(
            question,
            ("Deleting…", Order::Delete(branch.name)),
            window,
            cx,
        );
    }

    /// Makes everything as it was before what is unfinished.
    pub(super) fn give_up(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let question = Question {
            title: "Give up?".into(),
            about: "Everything is as it was before. The conflicts that you have solved are lost.",
            yes: "Give up",
        };
        ask(question, ("Giving up…", Order::GiveUp), window, cx);
    }

    pub(super) fn want_to_discard(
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
                about: "It goes to the Trash, where you can get it back.",
                yes: "Delete",
            }
        } else {
            Question {
                title: format!("Discard the changes in {what}?"),
                about: "They are lost, and nobody can bring them back. What is staged stays.",
                yes: "Discard",
            }
        };
        ask(question, ("Discarding…", Order::Discard(files)), window, cx);
    }

    /// Has something done, one thing after the other. It goes on when another repository is selected meanwhile.
    pub(super) fn give(
        &mut self,
        what: &'static str,
        order: Order,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.works.is_some() {
            return;
        }
        self.works = Some(what);
        self.problem = None;
        let is_commit = matches!(order, Order::Commit { .. });
        let (project, repository) = (self.project.clone(), self.repository.clone());
        let documents = self.shared.app.documents.clone();
        cx.spawn_in(window, async move |work, cx| {
            let done = carry_out(order, &repository, &project, &documents).await;
            work.update_in(cx, |work, window, cx| {
                work.works = None;
                if is_commit && done.is_ok() {
                    work.message
                        .update(cx, |message, cx| message.set_value("", window, cx));
                }
                work.problem = done.err();
                cx.notify();
            })
        })
        .detach_and_log_err(cx);
        cx.notify();
    }
}

/// Gives the order when the user says yes.
fn ask(
    question: Question,
    (what, order): (&'static str, Order),
    window: &mut Window,
    cx: &mut Context<Work>,
) {
    let work = cx.entity();
    window.open_alert_dialog(cx, move |dialog, _, _| {
        let (work, order) = (work.clone(), order.clone());
        dialog
            .confirm()
            .title(question.title.clone())
            .description(question.about)
            .ok_text(question.yes)
            .on_ok(move |_, window, cx| {
                work.update(cx, |work, cx| work.give(what, order.clone(), window, cx));
                true
            })
    });
}
