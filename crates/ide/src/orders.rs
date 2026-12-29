//! Has something done with a Git repository, for every tab and panel that has buttons for it.
//!
//! It asks the user first when that is needed. When it is drawn, it says what Git does now, or why it did not work.

use std::{path::PathBuf, sync::Arc};

use gpui_kit::{
    component::{
        button::{Button, ButtonVariants as _},
        h_flex, ActiveTheme as _, IconName, Sizable as _, WindowExt as _,
    },
    *,
};
use rusty_app::{
    git::{carry_out, Order},
    projects::Project,
};

use crate::shared::Shared;

/// See the module.
pub struct Orders {
    repository: PathBuf,
    project: Arc<Project>,
    shared: Shared,
    /// What Git does now, for the user.
    works: Option<&'static str>,
    /// Why the last thing did not work.
    problem: Option<String>,
}

/// This was done, without a problem.
pub struct Done(pub Order);

impl EventEmitter<Done> for Orders {}

/// Asks before something is done.
pub struct Question {
    pub title: String,
    pub about: String,
    pub yes: &'static str,
}

impl Orders {
    pub fn new(repository: PathBuf, project: Arc<Project>, shared: Shared) -> Self {
        Self {
            repository,
            project,
            shared,
            works: None,
            problem: None,
        }
    }

    pub fn are_busy(&self) -> bool {
        self.works.is_some()
    }

    /// Has something done, one thing after the other. It goes on when nobody looks at it any more.
    pub fn give(&mut self, what: &'static str, order: Order, cx: &mut Context<Self>) {
        if self.are_busy() {
            return;
        }
        self.works = Some(what);
        self.problem = None;
        let (project, repository) = (self.project.clone(), self.repository.clone());
        let documents = self.shared.app.documents.clone();
        cx.spawn(async move |orders, cx| {
            let done = carry_out(order.clone(), &repository, &project, &documents).await;
            orders.update(cx, |orders, cx| {
                orders.works = None;
                match done {
                    Ok(()) => cx.emit(Done(order)),
                    Err(why) => orders.problem = Some(why),
                }
                cx.notify();
            })
        })
        .detach_and_log_err(cx);
        cx.notify();
    }

    /// Does something that changes files. The agent does not expect that, so the user is asked while it works.
    pub fn change_files(
        &mut self,
        what: &'static str,
        order: Order,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.shared.state.read(cx).working.is_empty() {
            self.give(what, order, cx);
            return;
        }
        let question = Question {
            title: "Do this while the agent works?".into(),
            about: "Files may change that it has read already.".into(),
            yes: "Do it",
        };
        self.ask(question, (what, order), window, cx);
    }

    /// Has it done when the user says yes.
    pub fn ask(
        &mut self,
        question: Question,
        (what, order): (&'static str, Order),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let orders = cx.entity();
        window.open_alert_dialog(cx, move |dialog, _, _| {
            let (orders, order) = (orders.clone(), order.clone());
            dialog
                .confirm()
                .title(question.title.clone())
                .description(question.about.clone())
                .ok_text(question.yes)
                .on_ok(move |_, _, cx| {
                    orders.update(cx, |orders, cx| orders.give(what, order.clone(), cx));
                    true
                })
        });
    }
}

impl Render for Orders {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let news = div().id("git-news").text_xs();
        if let Some(what) = self.works {
            return news.text_color(cx.theme().muted_foreground).child(what);
        }
        let Some(why) = self.problem.clone() else {
            return news;
        };
        let put_away = Button::new("put-away-problem")
            .ghost()
            .xsmall()
            .icon(IconName::Close)
            .tooltip("Put away")
            .on_click(cx.listener(|orders, _, _, cx| {
                orders.problem = None;
                cx.notify();
            }));
        let why = h_flex()
            .items_start()
            .child(div().flex_1().min_w_0().child(why))
            .child(put_away);
        news.max_h(rems(10.))
            .overflow_y_scroll()
            .text_color(cx.theme().danger)
            .child(why)
    }
}
