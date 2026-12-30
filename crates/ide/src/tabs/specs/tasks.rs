//! Draws the tasks of a change. The user can tick them, and see what each of them asks for.

use std::path::PathBuf;

use gpui_kit::{
    component::{
        button::{Button, ButtonVariants as _},
        checkbox::Checkbox,
        h_flex,
        text::{TextView, TextViewState},
        v_flex, IconName, Sizable as _,
    },
    *,
};
use rusty_app::specs::Task;

use crate::{rows::quiet, shared::heading};

use super::{Form, SpecsTab};

impl SpecsTab {
    pub(super) fn draw_tasks(
        &self,
        tasks: &[Task],
        open: Option<&(usize, Entity<TextViewState>)>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        if tasks.is_empty() {
            return quiet("There are no tasks in this file.", cx);
        }
        let numbered: Vec<_> = tasks.iter().enumerate().collect();
        let phases = numbered.chunk_by(|(_, one), (_, next)| one.phase == next.phase);
        let phases = phases.map(|tasks| {
            let lines = tasks.iter().map(|(place, task)| {
                let about = open
                    .filter(|(open, _)| open == place)
                    .map(|(_, about)| about);
                self.draw_task(*place, task, about, cx)
            });
            let lines: Vec<_> = lines.collect();
            let heading = heading(tasks[0].1.phase.clone(), cx);
            v_flex().gap_2().child(heading).children(lines)
        });
        let phases: Vec<_> = phases.collect();
        v_flex().gap_6().children(phases)
    }

    fn draw_task(
        &self,
        place: usize,
        task: &Task,
        about: Option<&Entity<TextViewState>>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let arrow = if about.is_some() {
            IconName::ChevronDown
        } else {
            IconName::ChevronRight
        };
        let more = Button::new(("about-task", place))
            .ghost()
            .xsmall()
            .icon(arrow)
            .tooltip("What to do")
            .on_click(cx.listener(move |tab, _, _, cx| tab.open_task(place, cx)));
        let file = self.shown.as_ref().map(|shown| shown.file.clone());
        let ticked = task.clone();
        let tick = cx.listener(move |tab, _: &bool, _, cx| {
            if let Some(file) = file.clone() {
                tab.tick(file, ticked.clone(), cx);
            }
        });
        let line = Checkbox::new(("task", place))
            .label(task.title())
            .checked(task.is_done)
            .on_change(tick);
        let about = about.map(|about| {
            let text = TextView::new(about).selectable(true);
            div().pl_12().text_sm().child(text)
        });
        v_flex()
            .gap_1()
            .child(
                h_flex()
                    .items_start()
                    .gap_2()
                    .child(more)
                    .child(div().flex_1().min_w_0().child(line)),
            )
            .children(about)
    }

    /// Shows what the task asks for, or hides it.
    fn open_task(&mut self, place: usize, cx: &mut Context<Self>) {
        let Some(shown) = &mut self.shown else {
            return;
        };
        if let Form::Tasks { tasks, open } = &mut shown.form {
            let is_open = open.as_ref().is_some_and(|(open, _)| *open == place);
            let about = tasks.get(place).filter(|_| !is_open);
            *open = about.map(|task| {
                let about = task.about.clone();
                (place, cx.new(|cx| TextViewState::markdown(&about, cx)))
            });
        }
        cx.notify();
    }

    fn tick(&self, file: PathBuf, task: Task, cx: &mut Context<Self>) {
        let (project, shared) = (self.project.clone(), self.shared.clone());
        cx.spawn(async move |tab, cx| {
            // The user may be typing in the same file.
            let settled = shared.app.documents.settle(&file).await;
            let ticked = match settled {
                Ok(()) => project.specs().tick(file, task).await,
                Err(why) => Err(why),
            };
            tab.update(cx, |tab, cx| {
                if let Err(why) = ticked {
                    tab.shared.tell(why, cx);
                }
                tab.read(cx);
            })
        })
        .detach_and_log_err(cx);
    }
}
