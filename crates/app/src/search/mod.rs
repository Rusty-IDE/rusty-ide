//! Finds files, folders and lines in the whole project.
//!
//! It sees the same files as the agent, because it uses the search of the core: nothing that Git ignores, no dependencies,
//! and nothing that is large or not text. Each repository in the folder is searched by its own rules.
//!
//! [`Wanted`] is what the user looks for, and `mention.rs` finds the files that a message names with an `@`.
//!
//! # State it owns
//! None. It looks at the disk each time, so what it finds is never old.

mod line;
mod mention;
#[cfg(test)]
mod tests;

use std::{path::Path, sync::Arc};

use regex::{Regex, RegexBuilder};
use rusty_core::{
    protocol::WorkspacePath,
    tools::{DiskFiles, EntryKind, SearchFor, SearchHit, SearchQuery},
};
use tokio_util::sync::CancellationToken;

pub use self::{
    line::Line,
    mention::{mention, Mention},
};
use crate::{threads::blocking, Threads};
pub(crate) use mention::has_mention;

/// The most lines that are shown. Whoever finds more has to look for something rarer.
const MOST_LINES: usize = 2_000;

/// The most files that are shown because of their name.
const MOST_NAMES: usize = 20;

/// What the user looks for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Wanted {
    pub text: String,
    /// Upper and lower case are different.
    pub case: bool,
    /// Not a part of a longer word.
    pub word: bool,
    /// The text is a regular expression.
    pub pattern: bool,
}

impl Wanted {
    /// The flags in it win over those of the core, which does not care for upper and lower case.
    fn expression(&self) -> String {
        let text = if self.pattern {
            self.text.clone()
        } else {
            regex::escape(&self.text)
        };
        let text = if self.word {
            format!(r"\b{{start-half}}(?:{text})\b{{end-half}}")
        } else {
            text
        };
        let case = if self.case { "(?-i)" } else { "" };
        format!("{case}{text}")
    }

    fn matcher(&self) -> Result<Regex, String> {
        let matcher = RegexBuilder::new(&self.expression())
            .case_insensitive(true)
            .build();
        matcher.map_err(|_| "This is not a valid pattern.".into())
    }
}

/// A file or folder of the project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// As seen from the folder of the project.
    pub path: String,
    pub is_folder: bool,
}

/// The lines that were found in a file. There is at least one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InFile {
    /// As seen from the folder of the project.
    pub path: String,
    pub lines: Vec<Line>,
}

/// What a search found.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Results {
    /// Files with such a name. The best come first.
    pub names: Vec<Found>,
    pub files: Vec<InFile>,
    /// How many more lines there are.
    pub left_out: usize,
}

/// See the module. Cheap to share.
#[derive(Clone)]
pub struct Search {
    files: DiskFiles,
    threads: Threads,
}

impl Search {
    /// Fails when the folder does not exist.
    pub fn new(project: &Path, threads: Threads) -> Result<Self, String> {
        let files = DiskFiles::new(project).map_err(|why| why.to_string())?;
        Ok(Self { files, threads })
    }

    /// Finds names and lines. Whoever stops waiting ends the search. The error is for the user.
    pub async fn find(&self, wanted: &Wanted) -> Result<Results, String> {
        let matcher = wanted.matcher()?;
        let query = SearchQuery {
            find: SearchFor::Pattern(wanted.expression()),
            folder: WorkspacePath::default(),
            only: Vec::new(),
            limit: MOST_LINES,
        };
        self.look(move |files, cancel| {
            let mut all = all(files, cancel)?;
            all.retain(|found| !found.is_folder);
            let lines = files.find(&query, cancel).map_err(|why| why.to_string())?;
            Ok(Results {
                names: best(&all, &matcher, MOST_NAMES),
                files: by_file(lines.hits, &matcher),
                left_out: lines.left_out,
            })
        })
        .await
    }

    /// All files and folders, to pick from with [`named`].
    pub async fn all(&self) -> Result<Arc<[Found]>, String> {
        self.look(|files, cancel| all(files, cancel).map(Into::into))
            .await
    }

    async fn look<T: Send + 'static>(
        &self,
        work: impl FnOnce(&DiskFiles, &CancellationToken) -> Result<T, String> + Send + 'static,
    ) -> Result<T, String> {
        let (files, cancel) = (self.files.clone(), CancellationToken::new());
        // The work goes on elsewhere, and hears of it when nobody waits any more.
        let _ends_with_this = cancel.clone().drop_guard();
        self.threads
            .run(blocking(move || work(&files, &cancel)))
            .await
    }
}

/// The files and folders with this in their name. The best come first.
pub fn named(all: &[Found], text: &str, most: usize) -> Vec<Found> {
    let wanted = Wanted {
        text: text.into(),
        ..Wanted::default()
    };
    let matcher = wanted.matcher();
    matcher.map_or_else(|_| Vec::new(), |matcher| best(all, &matcher, most))
}

fn all(files: &DiskFiles, cancel: &CancellationToken) -> Result<Vec<Found>, String> {
    let all = files.all(cancel).map_err(|why| why.to_string())?;
    let all = all.into_iter().map(|entry| Found {
        path: entry.path.as_str().into(),
        is_folder: entry.kind == EntryKind::Folder,
    });
    Ok(all.collect())
}

/// A name that begins with it is better than one that has it later, and a short path is better than a long one.
fn best(all: &[Found], matcher: &Regex, most: usize) -> Vec<Found> {
    // Only whoever writes a `/` thinks of the folders around it.
    let is_path = matcher.as_str().contains('/');
    let fitting = all.iter().filter_map(|found| {
        let name = found.path.rsplit('/').next().filter(|_| !is_path);
        let place = matcher.find(name.unwrap_or(&found.path))?.start();
        Some(((place, found.path.len()), found))
    });
    let mut fitting: Vec<_> = fitting.collect();
    fitting.sort_by_key(|(order, _)| *order);
    let best = fitting.into_iter().take(most);
    best.map(|(_, found)| found.clone()).collect()
}

/// The lines come sorted by file.
fn by_file(hits: Vec<SearchHit>, matcher: &Regex) -> Vec<InFile> {
    let mut files: Vec<InFile> = Vec::new();
    for hit in hits {
        let line = Line::new(hit.line, &hit.text, matcher);
        match files.last_mut() {
            Some(file) if file.path == hit.path.as_str() => file.lines.push(line),
            _ => files.push(InFile {
                path: hit.path.as_str().into(),
                lines: vec![line],
            }),
        }
    }
    files
}
