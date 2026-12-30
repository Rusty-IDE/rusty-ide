//! The skills and the workflows of a project: Markdown files that tell the agent how to work.
//!
//! # What it does
//! Each kind is a [`Shelf`]: it lists what there is, and makes new files. `skills.rs` and `workflows.rs` are the two, and
//! `read.rs` is the process that lists them again whenever a file changes. A file is edited like any other one.
//!
//! # State it owns
//! None. What was found is in the [shared state](crate::state), because the tabs and every chat show it.
//!
//! # Known weaknesses
//! A skill in the old JSON form is listed, but cannot be opened from here.

mod read;
mod skills;
#[cfg(test)]
mod tests;
mod workflows;

use std::{
    fs,
    io::{ErrorKind, Write as _},
    path::{Path, PathBuf},
    sync::Arc,
};

use async_trait::async_trait;

pub use self::read::ReadLibrary;
pub(crate) use self::{skills::Skills, workflows::Workflows};

/// Both kinds.
#[derive(Clone)]
pub struct Library {
    pub skills: Arc<dyn Shelf>,
    pub workflows: Arc<dyn Shelf>,
}

/// One kind of files. All errors are for the user.
#[async_trait]
pub trait Shelf: Send + Sync {
    /// Reads all of them.
    async fn list(&self) -> Listed;

    /// Makes a file with an example in it, for the user to change.
    async fn create(&self, title: String) -> Result<PathBuf, String>;

    /// Makes a file for something that comes with Rusty. From then on the project has its own.
    async fn customize(&self, name: String) -> Result<PathBuf, String>;
}

/// What is on a [`Shelf`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Listed {
    pub items: Vec<Item>,
    /// Which files cannot be used, and why.
    pub problems: Vec<String>,
}

/// A skill or a workflow.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    /// The core knows it by this name.
    pub name: String,
    /// What people call it.
    pub title: String,
    pub about: String,
    pub origin: Origin,
    /// Whether it is something to pick in a chat.
    pub can_pick: bool,
}

/// Where an [`Item`] comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Origin {
    /// From this file of the project, unless it cannot be told which one.
    Project(Option<PathBuf>),
    /// It comes with Rusty. The project can have its own instead.
    Rusty,
    /// It comes with Rusty, and always stays as it is.
    RustyOnly,
}

/// Writes a new file, with the folders around it. One that exists is left alone.
pub(crate) fn write_new(file: &Path, text: &str) -> Result<(), String> {
    let folder = file.parent().unwrap_or(file);
    let written = fs::create_dir_all(folder)
        .and_then(|()| fs::File::create_new(file))
        .and_then(|mut file| file.write_all(text.as_bytes()));
    written.map_err(|why| match why.kind() {
        ErrorKind::AlreadyExists => format!("{} exists already.", file.display()),
        _ => format!("{}: {why}", file.display()),
    })
}

/// A name for a file, such as `release-a-version` for "Release a version".
pub(crate) fn file_name(title: &str) -> Result<String, String> {
    let words = title.split(|letter: char| !letter.is_alphanumeric());
    let words: Vec<_> = words.filter(|word| !word.is_empty()).collect();
    if words.is_empty() {
        return Err("Give it a name with letters.".into());
    }
    Ok(words.join("-").to_lowercase())
}
