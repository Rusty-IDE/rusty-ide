//! Makes one list of what was found, so that only the lines that are seen have to be drawn.

use rusty_app::search::{Line, Results};

/// A line of the list.
#[derive(Clone)]
pub enum Row {
    /// What follows.
    Heading(String),
    /// A file with a fitting name. As seen from the folder of the project.
    Name(String),
    /// A file in which something was found, and how much.
    File(String, usize),
    /// A line of the file above it.
    Line(String, Line),
}

impl Row {
    /// The file that it stands for, and the line in it.
    pub fn place(&self) -> Option<(&str, Option<u32>)> {
        match self {
            Self::Heading(_) => None,
            Self::Name(path) | Self::File(path, _) => Some((path, None)),
            Self::Line(path, line) => Some((path, Some(line.number))),
        }
    }
}

pub fn rows(found: &Results) -> Vec<Row> {
    let mut rows = Vec::new();
    if !found.names.is_empty() {
        rows.push(Row::Heading("File names".into()));
        rows.extend(found.names.iter().map(|name| Row::Name(name.path.clone())));
    }
    if !found.files.is_empty() {
        rows.push(Row::Heading(count(found)));
    }
    for file in &found.files {
        rows.push(Row::File(file.path.clone(), file.lines.len()));
        let lines = file.lines.iter();
        rows.extend(lines.map(|line| Row::Line(file.path.clone(), line.clone())));
    }
    rows
}

/// Says honestly when not everything is shown.
fn count(found: &Results) -> String {
    let lines: usize = found.files.iter().map(|file| file.lines.len()).sum();
    let files = found.files.len();
    match (found.left_out, lines, files) {
        (0, 1, _) => "1 line".into(),
        (0, _, 1) => format!("{lines} lines in 1 file"),
        (0, ..) => format!("{lines} lines in {files} files"),
        (more, ..) => format!("The first {lines} lines, {more} more"),
    }
}
