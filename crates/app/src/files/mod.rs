//! The files of a project, to look at them. `replace.rs` writes files safely.
//!
//! The agent does not use this. It has tools of its own in the core, which also know what it may read.

mod replace;

use std::{fs, path::PathBuf};

use async_trait::async_trait;

use crate::{threads::blocking, Threads};

pub(crate) use self::replace::replace_file;

/// A bigger file would hold up the window.
const BIGGEST: u64 = 4 * 1024 * 1024;

/// Reads folders and files.
#[async_trait]
pub trait Files: Send + Sync {
    /// What is in a folder: first the folders, then the files, each by name.
    async fn list(&self, folder: PathBuf) -> Result<Vec<Entry>, String>;

    /// The text of a file. The error is for the user, for example when it is a picture.
    async fn read(&self, file: PathBuf) -> Result<String, String>;
}

/// Something in a folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub path: PathBuf,
    pub name: String,
    pub is_folder: bool,
}

/// The real ones.
pub struct FilesOnDisk(pub Threads);

#[async_trait]
impl Files for FilesOnDisk {
    async fn list(&self, folder: PathBuf) -> Result<Vec<Entry>, String> {
        self.0.run(blocking(move || list(folder))).await
    }

    async fn read(&self, file: PathBuf) -> Result<String, String> {
        self.0.run(blocking(move || read(file))).await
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

fn read(file: PathBuf) -> Result<String, String> {
    let size = fs::metadata(&file).map_err(|why| why.to_string())?.len();
    if size > BIGGEST {
        return Err("This file is too big to show.".into());
    }
    let bytes = fs::read(&file).map_err(|why| why.to_string())?;
    if bytes.contains(&0) {
        return Err("This file is not text.".into());
    }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}
