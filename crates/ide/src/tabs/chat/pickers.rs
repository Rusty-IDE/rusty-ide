//! Lets the user pick what counts for the next message: how hard the model thinks, the mode, the skill, and the workflow.

use gpui_kit::{
    component::{
        button::Button,
        menu::{DropdownMenu as _, PopupMenu, PopupMenuItem},
        v_flex, ActiveTheme as _, Disableable as _, Sizable as _,
    },
    *,
};
use rusty_app::{
    chats::{Mode, Wish, WorkflowWish},
    library::Listed,
    models::Effort,
    settings::Settings,
};

use crate::theme;

use super::Chat;

/// Something to pick, and what it changes.
struct Line {
    title: SharedString,
    about: SharedString,
    is_picked: bool,
    is_possible: bool,
    pick: Pick,
}

type Pick = Box<dyn Fn(&mut Chat, &mut App)>;

/// Picking it changes what the user wants for the next message.
fn wish(change: impl Fn(&mut Wish) + 'static) -> Pick {
    Box::new(move |chat, _| change(&mut chat.conversation.wish))
}

impl Chat {
    /// `None` when the model does not let anybody choose.
    pub(super) fn draw_efforts(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let model = self.shared.settings.read(cx).model.as_ref();
        let model = model.filter(|model| !model.efforts.is_empty())?;
        let button = Button::new("effort").label(format!("Effort: {}", effort_name(model.effort)));
        let lines = |chat: &Self, cx: &App| {
            let model = chat.shared.settings.read(cx).model.clone();
            let model = model.unwrap_or_default();
            let known = model.efforts.into_iter().map(Some);
            let lines = std::iter::once(None).chain(known).map(|effort| Line {
                title: effort_name(effort).into(),
                about: effort_about(effort).into(),
                is_picked: effort == model.effort,
                is_possible: true,
                pick: Box::new(move |chat, cx| {
                    let edit = |settings: &mut Settings| {
                        if let Some(model) = &mut settings.model {
                            model.effort = effort;
                        }
                    };
                    chat.shared.change_settings(edit, cx);
                }),
            });
            lines.collect()
        };
        Some(self.draw_picker("effort", button, lines, cx))
    }

    pub(super) fn draw_modes(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let now = self.conversation.wish.mode;
        let lines = |chat: &Self, _: &App| {
            let lines = Mode::ALL.into_iter().map(|mode| {
                let only_mode = Wish {
                    mode,
                    ..Wish::default()
                };
                let why_not = chat.conversation.why_not(&only_mode);
                Line {
                    title: mode.label().into(),
                    about: why_not.unwrap_or(mode.about()).into(),
                    is_picked: chat.conversation.wish.mode == mode,
                    is_possible: why_not.is_none(),
                    pick: wish(move |all| all.mode = mode),
                }
            });
            lines.collect()
        };
        self.draw_picker("mode", Button::new("mode").label(now.label()), lines, cx)
    }

    pub(super) fn draw_skills(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let picked = self.conversation.wish.skill.as_deref();
        let now = picked.unwrap_or(self.conversation.work().skill());
        let button = Button::new("skill")
            .icon(theme::skills_icon())
            .label(now.to_owned());
        let lines = |chat: &Self, cx: &App| {
            let open = chat.conversation.work().skill().to_owned();
            let picked = chat.conversation.wish.skill.as_deref().unwrap_or(&open);
            let skills = &chat.shared.state.read(cx).skills.items;
            let skills = skills.iter().filter(|skill| skill.can_pick).map(|skill| {
                let name = skill.name.clone();
                // The open one goes on by itself.
                let other = (name != open).then_some(name);
                Line {
                    title: skill.title.clone().into(),
                    about: skill.about.clone().into(),
                    is_picked: skill.name == picked,
                    is_possible: true,
                    pick: wish(move |all| all.skill.clone_from(&other)),
                }
            });
            skills.collect()
        };
        self.draw_picker("skill", button, lines, cx)
    }

    pub(super) fn draw_workflows(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let workflows = &self.shared.state.read(cx).workflows;
        let button = Button::new("workflow")
            .icon(theme::workflows_icon())
            .label(self.workflow_title(workflows));
        self.draw_picker("workflow", button, Self::workflow_lines, cx)
    }

    fn workflow_title(&self, workflows: &Listed) -> String {
        let open = self.conversation.work().workflow();
        match &self.conversation.wish.workflow {
            Some(WorkflowWish::Start(name)) => {
                let mut all = workflows.items.iter();
                let title = all.find(|workflow| workflow.name == *name);
                title.map_or(name.clone(), |workflow| workflow.title.clone())
            }
            None => open
                .filter(|open| open.is_open)
                .map_or("No workflow".into(), |open| open.title),
            Some(WorkflowWish::GiveUp) => "No workflow".into(),
        }
    }

    fn workflow_lines(&self, cx: &App) -> Vec<Line> {
        let wanted = &self.conversation.wish.workflow;
        let open = self.conversation.work().workflow();
        let open = open.filter(|open| open.is_open);
        let none = match &open {
            Some(open) => format!("Give up “{}”", open.title),
            None => "No workflow".into(),
        };
        let has_open = open.is_some();
        let without = Line {
            title: none.into(),
            about: "Plain messages, without fixed steps".into(),
            is_picked: match wanted {
                None => !has_open,
                Some(wanted) => *wanted == WorkflowWish::GiveUp,
            },
            is_possible: true,
            pick: wish(move |all| all.workflow = has_open.then_some(WorkflowWish::GiveUp)),
        };
        let goes_on = open.map(|open| Line {
            title: open.title.into(),
            about: "Goes on where it is".into(),
            is_picked: wanted.is_none(),
            is_possible: true,
            pick: wish(|all| all.workflow = None),
        });
        let mode = self.conversation.wish.mode;
        let workflows = &self.shared.state.read(cx).workflows.items;
        let starts = workflows.iter().map(|workflow| {
            let start = WorkflowWish::Start(workflow.name.clone());
            Line {
                title: format!("Start “{}”", workflow.title).into(),
                about: workflow.about.clone().into(),
                is_picked: wanted.as_ref() == Some(&start),
                is_possible: mode == Mode::Work,
                pick: wish(move |all| all.workflow = Some(start.clone())),
            }
        });
        let first = std::iter::once(without).chain(goes_on);
        first.chain(starts).collect()
    }

    /// A button with a menu. The lines are asked for when it opens.
    fn draw_picker(
        &self,
        what: &'static str,
        button: Button,
        lines: impl Fn(&Self, &App) -> Vec<Line> + 'static,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let works = self.conversation.is_working();
        let hint = if works {
            format!("The {what} can change when the agent is done")
        } else {
            format!("The {what} for your next message")
        };
        let chat = cx.entity();
        button
            .outline()
            .small()
            .dropdown_caret(true)
            .disabled(works)
            .tooltip(hint)
            .dropdown_menu(move |menu, _, cx| {
                let lines = lines(chat.read(cx), cx);
                let menu = menu.max_h(px(420.)).scrollable(true);
                let items = lines.into_iter().map(|line| draw_line(&chat, line));
                items.fold(menu, PopupMenu::item)
            })
    }
}

fn effort_name(effort: Option<Effort>) -> &'static str {
    match effort {
        None => "Usual",
        Some(Effort::Low) => "Low",
        Some(Effort::Medium) => "Medium",
        Some(Effort::High) => "High",
        Some(Effort::ExtraHigh) => "Extra high",
        Some(Effort::Max) => "Max",
    }
}

fn effort_about(effort: Option<Effort>) -> &'static str {
    match effort {
        None => "As much thinking as the provider finds right",
        Some(Effort::Low) => "Fast, for simple tasks",
        Some(Effort::Medium) => "Some thinking",
        Some(Effort::High) => "A lot of thinking, for hard tasks",
        Some(Effort::ExtraHigh) => "Even more thinking. Slower, and uses more",
        Some(Effort::Max) => "As much as the model can. The slowest, and uses the most",
    }
}

fn draw_line(chat: &Entity<Chat>, line: Line) -> PopupMenuItem {
    let Line {
        title,
        about,
        is_picked,
        is_possible,
        pick,
    } = line;
    let (chat, name) = (chat.clone(), title.clone());
    PopupMenuItem::element(move |_, cx| {
        v_flex().max_w(rems(26.)).py_1().child(title.clone()).child(
            div()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .whitespace_normal()
                .line_clamp(2)
                .child(about.clone()),
        )
    })
    .accessibility_label(name)
    .checked(is_picked)
    .disabled(!is_possible)
    .on_click(move |_, window, cx| {
        chat.update(cx, |chat, cx| {
            pick(chat, cx);
            chat.problem = None;
            // The message is what comes next.
            chat.text.update(cx, |text, cx| text.focus(window, cx));
            cx.notify();
        });
    })
}
