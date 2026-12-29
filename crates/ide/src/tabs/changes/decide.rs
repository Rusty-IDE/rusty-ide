//! The buttons to keep or undo what the agent changed in a chat.

use std::{future::Future, sync::Arc};

use gpui_kit::{
    component::{
        button::Button, h_flex, ActiveTheme as _, Disableable as _, Sizable as _, WindowExt as _,
    },
    *,
};
use rusty_app::{
    changes::{Changes, OpenChanges, Stage},
    chats::ChatId,
    projects::Project,
};

use crate::shared::Shared;

use super::choose::{ChosenFiles, Texts};

const UNDO: Texts = Texts {
    title: "Undo these changes?",
    about: "These files become as they were before the agent worked. The agent is told.",
    warning: "Someone else changed this file afterwards. Undoing loses that, too.",
    yes: "Undo",
};

const KEEP_DRAFTS: Texts = Texts {
    title: "Write these drafts into the project?",
    about: "The drafts of the other files are discarded. The agent is told.",
    warning: "Someone else changed this file meanwhile. The draft takes its place.",
    yes: "Write",
};

/// See the module. It is drawn beside what says how much changed.
pub struct Decide {
    chat: ChatId,
    changes: Arc<dyn Changes>,
    shared: Shared,
    /// Why nothing was kept or undone.
    problem: Option<String>,
    /// Keeps or undoes now.
    works: Option<Task<()>>,
    _follows: Subscription,
}

impl Decide {
    pub fn new(chat: ChatId, project: &Project, shared: Shared, cx: &mut Context<Self>) -> Self {
        Self {
            chat,
            changes: project.changes().clone(),
            _follows: cx.observe(&shared.state, |decide, _, cx| {
                decide.problem = None;
                cx.notify();
            }),
            shared,
            problem: None,
            works: None,
        }
    }

    /// What can be kept or undone.
    pub fn open(&self, cx: &App) -> Option<Arc<OpenChanges>> {
        self.shared.state.read(cx).changes.get(&self.chat).cloned()
    }

    fn keep(&mut self, except: Vec<String>, cx: &mut Context<Self>) {
        let (changes, chat) = (self.changes.clone(), self.chat);
        self.work(async move { changes.keep(chat, except).await }, cx);
    }

    fn undo(&mut self, except: Vec<String>, cx: &mut Context<Self>) {
        let (changes, chat) = (self.changes.clone(), self.chat);
        self.work(async move { changes.undo(chat, except).await }, cx);
    }

    fn work(
        &mut self,
        work: impl Future<Output = Result<(), String>> + 'static,
        cx: &mut Context<Self>,
    ) {
        self.problem = None;
        self.works = Some(cx.spawn(async move |decide, cx| {
            let done = work.await;
            let shown = decide.update(cx, |decide, cx| {
                decide.works = None;
                decide.problem = done.err();
                cx.notify();
            });
            // The tab may be closed already.
            drop(shown);
        }));
        cx.notify();
    }

    /// Asks first when a draft would take the place of what someone else wrote.
    fn want_to_keep(&mut self, open: &OpenChanges, window: &mut Window, cx: &mut Context<Self>) {
        let is_draft = open.stage == Stage::Drafts;
        if is_draft && open.files.iter().any(|file| file.changed_by_others) {
            Self::ask(open, KEEP_DRAFTS, Self::keep, window, cx);
        } else {
            self.keep(Vec::new(), cx);
        }
    }

    fn want_to_discard(window: &mut Window, cx: &mut Context<Self>) {
        let decide = cx.entity();
        window.open_alert_dialog(cx, move |dialog, _, _| {
            let decide = decide.clone();
            dialog
                .confirm()
                .title("Discard all drafts?")
                .description("The project stays as it is. The agent is told.")
                .ok_text("Discard")
                .on_ok(move |_, _, cx| {
                    decide.update(cx, |decide, cx| decide.undo(Vec::new(), cx));
                    true
                })
        });
    }

    /// Asks which files, and does it with them. `then` gets those that are left out.
    fn ask(
        open: &OpenChanges,
        texts: Texts,
        then: fn(&mut Self, Vec<String>, &mut Context<Self>),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let files = cx.new(|_| ChosenFiles::new(open, texts));
        let decide = cx.entity();
        window.open_alert_dialog(cx, move |dialog, _, _| {
            let (chosen, decide) = (files.clone(), decide.clone());
            dialog
                .confirm()
                .title(texts.title)
                .description(files.clone())
                .ok_text(texts.yes)
                .on_ok(move |_, _, cx| {
                    let except = chosen.read(cx).except();
                    if let Some(except) = except.clone() {
                        decide.update(cx, |decide, cx| then(decide, except, cx));
                    }
                    // Without a file there is nothing to do, so the question stays.
                    except.is_some()
                })
        });
    }
}

impl Render for Decide {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(open) = self.open(cx) else {
            return h_flex();
        };
        let works = self.works.is_some();
        let are_drafts = open.stage == Stage::Drafts;
        let (keep, undo) = if are_drafts {
            ("Writes the drafts into the project", "Discard…")
        } else {
            (
                "The changes stay, and can no longer be undone here",
                "Undo…",
            )
        };
        let to_keep = open.clone();
        let keep = Button::new("keep")
            .small()
            .label("Keep")
            .tooltip(keep)
            .disabled(works)
            .on_click(cx.listener(move |decide, _, window, cx| {
                decide.want_to_keep(&to_keep, window, cx);
            }));
        let undo = Button::new("undo")
            .small()
            .label(undo)
            .disabled(works)
            .on_click(cx.listener(move |_, _, window, cx| {
                if are_drafts {
                    Self::want_to_discard(window, cx);
                } else {
                    Self::ask(&open, UNDO, Self::undo, window, cx);
                }
            }));
        let problem = self
            .problem
            .clone()
            .map(|why| div().text_sm().text_color(cx.theme().danger).child(why));
        h_flex().gap_2().children(problem).child(keep).child(undo)
    }
}

/// Such as "4 files changed".
pub fn how_many(open: &OpenChanges) -> String {
    let files = match open.files.len() {
        1 => "1 file".into(),
        many => format!("{many} files"),
    };
    match open.stage {
        Stage::Finished => format!("{files} changed"),
        Stage::Unfinished => format!("{files} changed, but the work is not finished"),
        Stage::Drafts => format!("Drafts of {files}, not in the project yet"),
    }
}
