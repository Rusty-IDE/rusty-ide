//! Looks for folders with a repository.
//!
//! One may be inside another one, and be ignored by it. So ignored folders are looked at, too, except where nobody keeps a
//! repository of their own.

use std::{
    env,
    ffi::OsStr,
    fs, io,
    path::{Path, PathBuf},
};

use crate::threads::blocking;

/// Holds what was downloaded or built.
const NEVER_LOOKED_AT: [&str; 2] = ["node_modules", "target"];

/// Tells about every folder with `.git` in it, in this folder and all folders inside. The error is about this folder itself: one
/// in it may belong to someone else, or be gone by now.
pub async fn inside(folder: &Path, mut found: impl FnMut(PathBuf)) -> Result<(), String> {
    let mut left = vec![folder.to_owned()];
    while let Some(next) = left.pop() {
        // Each folder on its own, so that the search can be stopped between two.
        let looked_at = blocking({
            let next = next.clone();
            move || Ok(look_at(&next))
        });
        match looked_at.await? {
            Ok(content) => {
                left.extend(content.folders);
                if content.has_git {
                    found(next);
                }
            }
            Err(why) if next == folder => return Err(why.to_string()),
            Err(_) => {}
        }
    }
    Ok(())
}

/// The nearest folder around this one with `.git` in it, but not the home folder of the user or one around that.
pub fn around(folder: &Path) -> Option<&Path> {
    let home = env::home_dir().unwrap_or_default();
    let mut around = folder.ancestors().skip(1);
    around.find(|folder| folder.join(".git").exists() && !home.starts_with(folder))
}

/// Whether the search goes into a folder with this name.
pub fn may_hold_one(name: &OsStr) -> bool {
    let is_hidden = name.as_encoded_bytes().starts_with(b".");
    !is_hidden && !NEVER_LOOKED_AT.iter().any(|never| name == *never)
}

struct Content {
    has_git: bool,
    folders: Vec<PathBuf>,
}

fn look_at(folder: &Path) -> io::Result<Content> {
    let mut content = Content {
        has_git: false,
        folders: Vec::new(),
    };
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let name = entry.file_name();
        if name == ".git" {
            content.has_git = true;
        } else if entry.file_type()?.is_dir() && may_hold_one(&name) {
            // A link is no folder here, so there are no circles.
            content.folders.push(entry.path());
        }
    }
    Ok(content)
}
