//! Shows changed lines, for every tab that has some.

use gpui_kit::{
    component::{
        alert::Alert,
        button::Button,
        diff::{Diff, DiffFile, DiffMode, DiffState},
        v_flex, Sizable as _,
    },
    *,
};

/// Changed lines of some files, in one column or two.
pub struct Lines {
    state: Entity<DiffState>,
    /// Files that cannot be shown, and why.
    problems: Vec<String>,
}

impl Lines {
    pub fn new(cx: &mut App) -> Self {
        Self {
            state: cx.new(|cx| DiffState::new([], cx)),
            problems: Vec::new(),
        }
    }

    /// Shows these files, each with what Git would write down about it. The same again would scroll to the beginning.
    pub fn show<'a>(&mut self, files: impl Iterator<Item = (&'a str, &'a str)>, cx: &mut App) {
        self.problems.clear();
        let mut shown = Vec::new();
        for (name, patch) in files {
            match DiffFile::parse(patch) {
                Ok(parsed) => shown.extend(parsed),
                Err(why) => self.problems.push(format!("{name} cannot be shown: {why}")),
            }
        }
        self.state
            .update(cx, |state, cx| state.set_files(shown, cx));
    }

    /// Changes between one column and two.
    pub fn turn(&self, cx: &mut App) {
        self.state.update(cx, |lines, cx| {
            let other = match lines.mode() {
                DiffMode::Split => DiffMode::Unified,
                _ => DiffMode::Split,
            };
            lines.set_mode(other, cx);
        });
    }

    /// The button for that. What it does when it is clicked is up to the tab.
    pub fn turn_button(&self, cx: &App) -> Button {
        let other = match self.state.read(cx).mode() {
            DiffMode::Split => "One column",
            _ => "Side by side",
        };
        Button::new("turn").small().label(other)
    }

    /// Fills the place it gets.
    pub fn draw(&self) -> impl IntoElement {
        let problems = self.problems.iter().enumerate();
        let problems = problems.map(|(place, why)| Alert::error(("not-shown", place), why.clone()));
        v_flex().flex_1().min_h_0().children(problems).child(
            div()
                .flex_1()
                .min_h_0()
                .child(Diff::new(&self.state).size_full()),
        )
    }
}
