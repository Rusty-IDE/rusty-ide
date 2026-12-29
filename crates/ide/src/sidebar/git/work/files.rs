//! Draws the lists with the files.

use std::path::Path;

use gpui_kit::{
    component::{
        button::{Button, ButtonVariants as _},
        h_flex, ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _,
    },
    TestSupportExt as _, *,
};
use rusty_app::git::{Change, List, ListedFile, Order};

use crate::{
    shared::{folder_heading, name_of},
    sidebar::OpenTab,
    tabs::{difference::FileInGit, What},
    theme,
};

use super::{Line, Work};

/// The buttons of a line are only seen where the mouse is.
const LINE: &str = "git-line";

impl Work {
    /// Only the lines that are seen are drawn, because there can be thousands.
    pub(super) fn draw_files(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let is_clean = self.standing.is_some() && self.lines.is_empty();
        let hint = is_clean.then(|| {
            div()
                .px_3()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child("Everything is committed.")
        });
        let draw = cx.processor(|work, places: std::ops::Range<usize>, _, cx| {
            let lines = work.lines[places].iter();
            lines.map(|line| work.draw_line(line, cx)).collect()
        });
        let lines = uniform_list("git-files", self.lines.len(), draw).size_full();
        div().flex_1().min_h_0().children(hint).child(lines)
    }

    fn draw_line(&self, line: &Line, cx: &Context<Self>) -> AnyElement {
        match line {
            Line::Heading(list, count) => self.draw_heading(*list, *count, cx).into_any_element(),
            Line::File(file) => {
                let file = self.draw_file(file, cx);
                div().w_full().px_1().child(file).into_any_element()
            }
        }
    }

    fn draw_heading(&self, list: List, count: usize, cx: &Context<Self>) -> impl IntoElement {
        let name = match list {
            List::Conflicts => "Conflicts",
            List::Staged => "Staged",
            List::Changed => "Changes",
            List::New => "New files",
        };
        let all = move |work: &Self| work.files(|one| one == list);
        h_flex()
            .w_full()
            .h_7()
            .px_3()
            .gap_1()
            .child(folder_heading(format!("{name} ({count})"), cx).flex_1())
            // What does not fit together is decided file by file.
            .children(
                (list != List::Conflicts).then(|| self.draw_buttons(name.into(), list, all, cx)),
            )
    }

    /// Where the user sees what is with this file.
    pub(super) fn tab_of(&self, file: &ListedFile) -> OpenTab {
        let is_conflict = file.list == List::Conflicts;
        let file = FileInGit {
            repository: self.repository.clone(),
            list: file.list,
            path: file.path.clone(),
        };
        OpenTab(if is_conflict {
            What::Conflict(file)
        } else {
            What::Difference(file)
        })
    }

    fn draw_file(&self, file: &ListedFile, cx: &Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let hover = theme.accent;
        let id = SharedString::from(format!("{:?} {}", file.list, file.path));
        let listed = file.clone();
        let these = vec![file.clone()];
        let buttons = self.draw_buttons(id.clone(), file.list, move |_| these.clone(), cx);
        h_flex()
            .id(id)
            .test_support()
            .role(Role::Button)
            .aria_label(file.path.clone())
            .group(LINE)
            .w_full()
            .h_7()
            .px_2()
            .gap_2()
            .text_sm()
            .rounded(theme.radius)
            .cursor_pointer()
            .hover(|line| line.bg(hover))
            .on_click(cx.listener(move |work, _, _, cx| cx.emit(work.tab_of(&listed))))
            .child(draw_name(file, cx))
            .child(
                buttons
                    .opacity(0.)
                    .group_hover(LINE, |buttons| buttons.opacity(1.)),
            )
    }

    /// What can be done with these files, which are all in the same list.
    fn draw_buttons(
        &self,
        id: SharedString,
        list: List,
        files: impl Fn(&Self) -> Vec<ListedFile> + Clone + 'static,
        cx: &Context<Self>,
    ) -> Div {
        let button = |what: &str, hint: &'static str, icon: Icon| {
            Button::new(SharedString::from(format!("{what} {id}")))
                .ghost()
                .xsmall()
                .icon(icon)
                .tooltip(hint)
                .disabled(self.works.is_some())
        };
        if list == List::Staged {
            let unstage = button(
                "unstage",
                "Take out of the next commit",
                theme::minus_icon(),
            );
            return h_flex().child(unstage.on_click(cx.listener(move |work, _, window, cx| {
                cx.stop_propagation();
                let order = Order::Unstage(files(work));
                work.give("Taking out…", order, window, cx);
            })));
        }
        let hint = match list {
            List::Conflicts => "The conflict is solved",
            _ => "Stage: put into the next commit",
        };
        let to_discard = files.clone();
        let discard = (list != List::Conflicts).then(|| {
            let discard = button("discard", "Discard…", theme::undo_icon());
            discard.on_click(cx.listener(move |work, _, window, cx| {
                cx.stop_propagation();
                Self::want_to_discard(to_discard(work), window, cx);
            }))
        });
        let stage = button("stage", hint, Icon::new(IconName::Plus));
        let stage = stage.on_click(cx.listener(move |work, _, window, cx| {
            cx.stop_propagation();
            work.give("Staging…", Order::Stage(files(work)), window, cx);
        }));
        h_flex().children(discard).child(stage)
    }
}

/// What happened, the name, and the folder as far as there is room.
fn draw_name(file: &ListedFile, cx: &App) -> impl IntoElement {
    let path = Path::new(&file.path);
    let folder = path.parent().unwrap_or(path).display().to_string();
    let name = div().flex_none().max_w(relative(0.7)).truncate();
    let folder = div()
        .flex_1()
        .min_w_0()
        .truncate()
        .text_xs()
        .text_color(cx.theme().muted_foreground)
        .child(folder);
    h_flex()
        .flex_1()
        .min_w_0()
        .gap_2()
        .child(draw_change(file, cx))
        .child(name.child(name_of(path)))
        .child(folder)
}

/// A letter, as Git has it.
fn draw_change(file: &ListedFile, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    let (letter, color) = match (file.list, file.change) {
        (List::Conflicts, _) => ("!", theme.warning),
        (_, Change::Added) => ("A", theme.success),
        (_, Change::Edited) => ("M", theme.primary),
        (_, Change::Deleted) => ("D", theme.danger),
        (_, Change::Moved) => ("R", theme.primary),
    };
    div()
        .w_3()
        .flex_none()
        .text_xs()
        .text_color(color)
        .child(letter)
}
