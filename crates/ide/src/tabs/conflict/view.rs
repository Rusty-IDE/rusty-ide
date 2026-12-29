//! Draws what is around the text, and the question which side to take as a whole.

use gpui_kit::{
    component::{
        alert::Alert,
        button::{Button, ButtonVariants as _},
        h_flex, v_flex, ActiveTheme as _, Disableable as _, Sizable as _,
    },
    *,
};
use rusty_app::git::{Conflict, Side, Solution};

use crate::sidebar::OpenTab;

use super::{pick::Source, ConflictTab};

impl ConflictTab {
    fn draw_top(&self, buttons: Vec<Button>, cx: &App) -> impl IntoElement {
        let path = div().flex_1().min_w_0().truncate().text_sm();
        h_flex()
            .min_h(rems(2.75))
            .flex_none()
            .px_4()
            .gap_2()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(path.child(self.file.path.clone()))
            .children(buttons)
    }

    fn draw_buttons(&self, cx: &mut Context<Self>) -> Vec<Button> {
        let undecided = self.undecided().len();
        let all = |id, label, source, cx: &mut Context<Self>| {
            Button::new(id)
                .small()
                .label(label)
                .tooltip("For everything that is not decided yet")
                .disabled(self.works || undecided == 0)
                .on_click(cx.listener(move |tab, _, window, cx| tab.pick_all(source, window, cx)))
        };
        let label = match undecided {
            0 => "Mark as solved".into(),
            open => format!("{open} to decide"),
        };
        let solve = Button::new("solve")
            .primary()
            .small()
            .label(label)
            .tooltip("Write the result into the file")
            .disabled(self.works || undecided > 0)
            .on_click(cx.listener(|tab, _, window, cx| tab.solve(window, cx)));
        vec![
            all("all-yours", "All yours", Source::Yours, cx),
            all("all-theirs", "All theirs", Source::Theirs, cx),
            solve,
        ]
    }

    fn draw_columns(conflict: &Conflict, cx: &App) -> impl IntoElement {
        let column = |text: String| div().flex_1().min_w_0().truncate().px_3().child(text);
        h_flex()
            .flex_none()
            .py_1()
            .border_b_1()
            .border_color(cx.theme().border)
            .text_xs()
            .text_color(cx.theme().muted_foreground)
            .child(column(format!("Yours: {}", conflict.yours.name)))
            .child(column("Result".into()))
            .child(column(format!("Theirs: {}", conflict.theirs.name)))
    }

    /// Somebody else may have solved it already, such as the agent.
    fn draw_edited(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let keep = Button::new("keep-file")
            .xsmall()
            .label("Keep the file as it is")
            .disabled(self.works)
            .on_click(cx.listener(|tab, _, window, cx| tab.keep(window, cx)));
        h_flex()
            .flex_none()
            .px_3()
            .py_1()
            .gap_2()
            .text_sm()
            .text_color(cx.theme().warning)
            .child("The file has been edited already. What you pick here replaces that.")
            .child(keep)
    }

    /// For something that is no text, or that is deleted on one side.
    fn draw_whole(&self, conflict: &Conflict, cx: &mut Context<Self>) -> impl IntoElement {
        let why = if conflict.yours.has_file && conflict.theirs.has_file {
            "Both sides have changed this file, and it cannot be merged line by line."
        } else {
            "One side has deleted this file, and the other one has changed it."
        };
        let side = |id, whose, side: &Side, solution: Solution, cx: &mut Context<Self>| {
            let label = if side.has_file {
                format!("Take {whose} ({})", side.name)
            } else {
                format!("Delete it, like {}", side.name)
            };
            Button::new(id)
                .label(label)
                .disabled(self.works)
                .on_click(cx.listener(move |tab, _, window, cx| {
                    tab.solve_with(solution.clone(), window, cx);
                }))
        };
        let yours = side("whole-yours", "yours", &conflict.yours, Solution::Yours, cx);
        let theirs = side(
            "whole-theirs",
            "theirs",
            &conflict.theirs,
            Solution::Theirs,
            cx,
        );
        v_flex()
            .p_4()
            .gap_3()
            .text_sm()
            .child(why)
            .child(h_flex().gap_2().child(yours).child(theirs))
    }

    fn draw_solved(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let next = self.next().map(|next| {
            Button::new("next-conflict")
                .primary()
                .label("Next file")
                .on_click(cx.listener(move |_, _, _, cx| cx.emit(OpenTab(next.clone()))))
        });
        v_flex()
            .p_4()
            .gap_3()
            .text_sm()
            .child("There is no conflict in this file any more.")
            .child(h_flex().children(next))
    }
}

impl Render for ConflictTab {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let problem = self.problem.clone();
        let problem = problem.map(|why| Alert::error("not-solved", why));
        let tab = v_flex().size_full().bg(cx.theme().background);
        let is_text = !self.parts().is_empty();
        let buttons = if is_text {
            self.draw_buttons(cx)
        } else {
            Vec::new()
        };
        let tab = tab.child(self.draw_top(buttons, cx)).children(problem);
        let hint = |text: &str| div().p_4().text_sm().child(text.to_owned());
        let conflict = match &self.conflict {
            None => return tab.child(hint("Reading…")),
            Some(Err(why)) => return tab.child(hint(why)),
            Some(Ok(None)) => return tab.child(self.draw_solved(cx)),
            Some(Ok(Some(conflict))) => conflict,
        };
        let edited = conflict.is_edited.then(|| self.draw_edited(cx));
        let tab = tab.children(edited);
        if is_text {
            tab.child(Self::draw_columns(conflict, cx))
                .child(self.draw_parts(cx))
        } else {
            tab.child(self.draw_whole(conflict, cx))
        }
    }
}
