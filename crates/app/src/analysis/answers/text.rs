//! Writes short answers.

use rusty_code_health::Band;

/// Things in one line, and how many were left out.
pub fn list(all: impl IntoIterator<Item = String>, most: usize) -> String {
    let mut all = all.into_iter();
    let shown: Vec<_> = all.by_ref().take(most).collect();
    let shown = shown.join(", ");
    match all.count() {
        0 => shown,
        more => format!("{shown} and {more} more"),
    }
}

/// Paths of one folder written together, such as `src/{a.rs, b.rs}`, because long paths fill an answer quickly.
pub fn together(paths: &[String]) -> String {
    let mut folders: Vec<(&str, Vec<&str>)> = Vec::new();
    for path in paths {
        let (folder, name) = path.split_at(path.rfind('/').map_or(0, |slash| slash + 1));
        match folders.iter_mut().find(|(other, _)| *other == folder) {
            Some((_, names)) => names.push(name),
            None => folders.push((folder, vec![name])),
        }
    }
    let written = folders.iter().map(|(folder, names)| match &names[..] {
        [name] => format!("{folder}{name}"),
        names if folder.is_empty() => names.join(", "),
        names => format!("{folder}{{{}}}", names.join(", ")),
    });
    written.collect::<Vec<_>>().join(", ")
}

/// `1 file`, `2 files`.
pub fn count(number: usize, what: &str) -> String {
    match number {
        1 => format!("1 {what}"),
        _ => format!("{number} {what}s"),
    }
}

/// `7.2 of 10 (good)`.
pub fn score(score: f64) -> String {
    format!(
        "{score:.1} of 10 ({})",
        Band::of(score).label().to_lowercase()
    )
}

/// A heading and lines below it. A line without content is left out.
pub struct Card(String);

impl Card {
    pub fn new(heading: impl Into<String>) -> Self {
        Self(heading.into())
    }

    pub fn line(mut self, label: &str, content: impl AsRef<str>) -> Self {
        let content = content.as_ref();
        if !content.is_empty() {
            self.0 += &format!("\n- {label}: {content}");
        }
        self
    }

    pub fn finish(self) -> String {
        self.0
    }
}
