//! The lines of a file that an inline chat is about.

use std::{ops::RangeInclusive, path::PathBuf};

/// Longer texts are left out. The agent can read them itself, and only what it needs.
const LONGEST: usize = 8_000;

/// See the module.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spot {
    /// As seen from the folder of the project.
    pub file: PathBuf,
    /// Counted from 1.
    pub lines: RangeInclusive<usize>,
    /// What the user selected, or the line of the cursor.
    pub text: String,
}

impl Spot {
    /// The lines, for the user.
    pub fn label(&self) -> String {
        let (first, last) = (self.lines.start(), self.lines.end());
        if first == last {
            format!("Line {first}")
        } else {
            format!("Lines {first}–{last}")
        }
    }

    /// The same for the agent. The user does not see it, because they see the lines themselves.
    pub(super) fn told(&self) -> String {
        let (first, last) = (self.lines.start(), self.lines.end());
        let file = self.file.display();
        let place = format!("I write this in the file {file}, at the lines {first} to {last}");
        if self.text.trim().is_empty() || self.text.len() > LONGEST {
            format!("({place}.)")
        } else {
            format!("({place}, which are now:)\n{}", self.text)
        }
    }
}
