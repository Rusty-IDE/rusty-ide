//! The buttons to keep or undo what the agent changed in a chat.

use std::{future::Future, sync::Arc};

use gpui_kit::{
    component::{
        button::Button, h_flex, ActiveTheme as _, Disableable as _, Sizable as _, WindowExt as _,
    },
    *,
};
use rusty_app::{
    changes::{Changes, OpenChanges},
    chats::ChatId,
    projects::Project,
};

use crate::shared::Shared;

use super::undo::FilesToUndo;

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

    fn keep(&mut self, cx: &mut Context<Self>) {
        let (changes, chat) = (self.changes.clone(), self.chat);
        self.work(async move { changes.keep(chat).await }, cx);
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

    fn want_to_undo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(open) = self.open(cx) else {
            return;
        };
        let files = cx.new(|_| FilesToUndo::new(&open));
        let decide = cx.entity();
        window.open_alert_dialog(cx, move |dialog, _, _| {
            let (chosen, decide) = (files.clone(), decide.clone());
            dialog
                .confirm()
                .title("Undo these changes?")
                .description(files.clone())
                .ok_text("Undo")
                .on_ok(move |_, _, cx| {
                    let except = chosen.read(cx).except();
                    if let Some(except) = except.clone() {
                        decide.update(cx, |decide, cx| decide.undo(except, cx));
                    }
                    // Without a file there is nothing to do, so the question stays.
                    except.is_some()
                })
        });
    }
}

impl Render for Decide {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let works = self.works.is_some();
        let keep = Button::new("keep")
            .small()
            .label("Keep")
            .tooltip("The changes stay, and can no longer be undone here")
            .disabled(works)
            .on_click(cx.listener(|decide, _, _, cx| decide.keep(cx)));
        let undo = Button::new("undo")
            .small()
            .label("Undo…")
            .disabled(works)
            .on_click(cx.listener(|decide, _, window, cx| decide.want_to_undo(window, cx)));
        let problem = self
            .problem
            .clone()
            .map(|why| div().text_sm().text_color(cx.theme().danger).child(why));
        h_flex().gap_2().children(problem).child(keep).child(undo)
    }
}

/// Such as "4 files changed".
pub fn how_many(open: &OpenChanges) -> String {
    match open.files.len() {
        1 => "1 file changed".into(),
        many => format!("{many} files changed"),
    }
}
