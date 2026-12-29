//! The files of a project, to look at and to edit.
//!
//! [`Files`] is the disk. [`Documents`] are the files that are open for editing, and save themselves. `text.rs` takes care of
//! line ends, `watch.rs` hears of changes, and `replace.rs` writes files safely.
//!
//! The agent does not use this. It has tools of its own in the core, which also know what it may read.

mod documents;
mod heard;
mod replace;
#[cfg(test)]
mod tests;
mod text;
mod watch;

use std::{
    fs,
    io::{self, ErrorKind, Write as _},
    path::{Component, Path, PathBuf},
    sync::Arc,
};

use async_trait::async_trait;

use crate::{platform::Platform, threads::blocking, Threads};

pub use self::{
    documents::{Documents, Editing, Shown, State},
    heard::Heard,
    text::{edits, moved},
    watch::{Changed, SystemWatcher, Tell, Watcher},
};
pub(crate) use self::{
    replace::replace_file,
    text::{edited, written},
};
use self::{replace::replace_with, text::LineEnds};

/// A bigger file would hold up the window.
const BIGGEST: u64 = 4 * 1024 * 1024;

/// Reads and changes folders and files. All errors are for the user.
#[async_trait]
pub trait Files: Send + Sync {
    /// What is in a folder: first the folders, then the files, each by name.
    async fn list(&self, folder: PathBuf) -> Result<Vec<Entry>, String>;

    /// The text of a file. This fails for example when it is a picture.
    async fn read(&self, file: PathBuf) -> Result<FileText, String>;

    /// Writes a text into a file, in place of the one the user knows. `None` when the user knows that the file is not there.
    async fn save(
        &self,
        file: PathBuf,
        text: Arc<str>,
        known: Option<Arc<str>>,
    ) -> Result<(), NotSaved>;

    /// Makes an empty file or folder, with the folders around it.
    async fn create(&self, path: PathBuf, kind: Kind) -> Result<(), String>;

    /// Gives a file or folder another name or place. Nothing else may be there.
    async fn rename(&self, from: PathBuf, to: PathBuf) -> Result<(), String>;

    /// Puts a file or folder where the user can get it back.
    async fn trash(&self, path: PathBuf) -> Result<(), String>;
}

/// Where something is with the name that the user typed, in this folder. It may name folders in between. The error is for the user.
pub fn place_of(folder: &Path, name: &str) -> Result<PathBuf, String> {
    let name = Path::new(name.trim());
    let is_plain = name
        .components()
        .all(|part| matches!(part, Component::Normal(_)));
    if name.as_os_str().is_empty() || !is_plain {
        return Err("This is not a name for a file or folder.".into());
    }
    Ok(folder.join(name))
}

/// What can be made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    File,
    Folder,
}

/// A file to show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileText {
    pub text: String,
    /// Why the user cannot change it, if so.
    pub read_only: Option<&'static str>,
}

/// Why a file is as it was.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotSaved {
    /// It does not hold the text that the user knows. Someone else changed it.
    Changed,
    Failed(String),
}

/// Something in a folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub path: PathBuf,
    pub name: String,
    pub is_folder: bool,
}

/// The real ones.
pub struct FilesOnDisk {
    pub threads: Threads,
    /// Knows the trash.
    pub platform: Arc<dyn Platform>,
}

#[async_trait]
impl Files for FilesOnDisk {
    async fn list(&self, folder: PathBuf) -> Result<Vec<Entry>, String> {
        self.threads.run(blocking(move || list(folder))).await
    }

    async fn read(&self, file: PathBuf) -> Result<FileText, String> {
        let read = move || read(&file).map(|(text, _)| text);
        self.threads.run(blocking(read)).await
    }

    async fn save(
        &self,
        file: PathBuf,
        text: Arc<str>,
        known: Option<Arc<str>>,
    ) -> Result<(), NotSaved> {
        let save = move || Ok(save(&file, &text, known.as_deref()));
        let saved = self.threads.run(blocking(save)).await;
        saved.unwrap_or_else(|why| Err(NotSaved::Failed(why)))
    }

    async fn create(&self, path: PathBuf, kind: Kind) -> Result<(), String> {
        self.threads
            .run(blocking(move || create(&path, kind)))
            .await
    }

    async fn rename(&self, from: PathBuf, to: PathBuf) -> Result<(), String> {
        self.threads.run(blocking(move || rename(&from, &to))).await
    }

    async fn trash(&self, path: PathBuf) -> Result<(), String> {
        let platform = self.platform.clone();
        self.threads
            .run(blocking(move || platform.trash(&path)))
            .await
    }
}

fn list(folder: PathBuf) -> Result<Vec<Entry>, String> {
    let entries = fs::read_dir(folder).map_err(|why| why.to_string())?;
    let entries = entries.flatten().filter_map(|entry| {
        let name = entry.file_name().to_string_lossy().into_owned();
        // Only Git and the Finder care about these.
        let is_shown = name != ".git" && name != ".DS_Store";
        is_shown.then(|| Entry {
            is_folder: entry.path().is_dir(),
            path: entry.path(),
            name,
        })
    });
    let mut entries: Vec<_> = entries.collect();
    entries.sort_by_key(|entry| (!entry.is_folder, entry.name.to_lowercase()));
    Ok(entries)
}

fn read(file: &Path) -> Result<(FileText, LineEnds), String> {
    let about = fs::metadata(file).map_err(|why| match why.kind() {
        ErrorKind::NotFound => "This file does not exist any more.".into(),
        _ => why.to_string(),
    })?;
    if about.len() > BIGGEST {
        return Err("This file is too big to show.".into());
    }
    let bytes = fs::read(file).map_err(|why| why.to_string())?;
    if bytes.contains(&0) {
        return Err("This file is not text.".into());
    }
    let protected = about.permissions().readonly();
    let protected = protected.then_some("This file is protected, so it cannot be changed.");
    let (text, read_only) = match String::from_utf8(bytes) {
        Ok(text) => (text, protected),
        Err(other) => (
            String::from_utf8_lossy(other.as_bytes()).into_owned(),
            Some(
                "This text is not in UTF-8. Saving would damage it, so it cannot be changed here.",
            ),
        ),
    };
    let (text, ends) = edited(text);
    Ok((FileText { text, read_only }, ends))
}

/// Between looking at the file and writing it there is a moment in which someone else could change it. It is too short to matter.
fn save(file: &Path, text: &str, known: Option<&str>) -> Result<(), NotSaved> {
    let failed = |why: io::Error| NotSaved::Failed(why.to_string());
    let Some(known) = known else {
        let new = fs::File::create_new(file).map_err(|why| match why.kind() {
            ErrorKind::AlreadyExists => NotSaved::Changed,
            _ => failed(why),
        })?;
        return (&new).write_all(text.as_bytes()).map_err(failed);
    };
    // A link stays one.
    let Ok(file) = file.canonicalize() else {
        return Err(NotSaved::Changed);
    };
    let (now, ends) = read(&file).map_err(|_| NotSaved::Changed)?;
    if now.text != known {
        return Err(NotSaved::Changed);
    }
    if let Some(why) = now.read_only {
        return Err(NotSaved::Failed(why.into()));
    }
    let permissions = fs::metadata(&file).map_err(failed)?.permissions();
    replace_with(&file, &written(text, ends), permissions).map_err(failed)
}

fn create(path: &Path, kind: Kind) -> Result<(), String> {
    if path.symlink_metadata().is_ok() {
        return Err(is_there(path));
    }
    let made = match kind {
        Kind::Folder => fs::create_dir_all(path),
        Kind::File => {
            let folder = path.parent().unwrap_or(Path::new("/"));
            fs::create_dir_all(folder).and_then(|()| fs::File::create_new(path).map(drop))
        }
    };
    made.map_err(|why| why.to_string())
}

fn rename(from: &Path, to: &Path) -> Result<(), String> {
    // Many disks take `a` and `A` for the same file. Then only the name changes.
    let is_itself = || matches!((from.canonicalize(), to.canonicalize()), (Ok(a), Ok(b)) if a == b);
    if to.symlink_metadata().is_ok() && !is_itself() {
        return Err(is_there(to));
    }
    fs::rename(from, to).map_err(|why| why.to_string())
}

fn is_there(path: &Path) -> String {
    let name = path.file_name().unwrap_or(path.as_os_str());
    format!("There is already something called {}.", name.display())
}
