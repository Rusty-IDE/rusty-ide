//! The tasks of a change, in its `tasks.md`.
//!
//! A task is a line such as `- [ ] **T1** Add the button. R1 (C1, C2)`, with what to do in the lines below, which are indented.

use std::{fs, path::Path};

use super::read;
use crate::files::replace_with;

/// Something to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Task {
    /// The heading it is below.
    pub phase: String,
    /// All that follows the box, as it is in the file.
    pub line: String,
    pub is_done: bool,
    /// How to do it, as Markdown.
    pub about: String,
}

impl Task {
    /// The line for people, without the marks of Markdown.
    pub fn title(&self) -> String {
        self.line.replace("**", "").replace('`', "")
    }

    /// All of them, in the order of the file.
    pub fn read(text: &str) -> Vec<Self> {
        let mut tasks = Vec::<Self>::new();
        let mut phase = "";
        for line in text.lines() {
            if let Some(heading) = line.strip_prefix("## ") {
                phase = heading.trim();
            } else if let Some((is_done, task)) = box_of(line) {
                tasks.push(Self {
                    phase: phase.into(),
                    line: task.into(),
                    is_done,
                    about: String::new(),
                });
            } else if let (true, Some(task)) = (line.starts_with([' ', '\t']), tasks.last_mut()) {
                // Each line stays one, because the files and the check have lines of their own.
                task.about.push_str(line.trim());
                task.about.push_str("  \n");
            }
        }
        tasks
    }
}

/// Changes the box of the task in the file, and nothing else.
pub fn tick(file: &Path, task: &Task) -> Result<(), String> {
    let text = read::text(file)?;
    let is_it = |line: &str| box_of(line.trim_end()) == Some((task.is_done, task.line.trim_end()));
    let mut lines: Vec<_> = text.split_inclusive('\n').map(str::to_owned).collect();
    let line = lines.iter_mut().find(|line| is_it(line));
    let line = line.ok_or("The tasks have changed meanwhile. Look at them again.")?;
    let ticked = if task.is_done { "- [ ]" } else { "- [x]" };
    line.replace_range(..ticked.len(), ticked);
    let written = fs::metadata(file)
        .and_then(|known| replace_with(file, &lines.concat(), known.permissions()));
    written.map_err(|why| format!("{}: {why}", file.display()))
}

/// Whether the box is ticked, and what follows it.
fn box_of(line: &str) -> Option<(bool, &str)> {
    let open = line.strip_prefix("- [ ] ").map(|task| (false, task));
    let done = line.strip_prefix("- [x] ").or(line.strip_prefix("- [X] "));
    open.or(done.map(|task| (true, task)))
}
