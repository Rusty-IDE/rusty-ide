//! Looks for Git repositories in a project.
//!
//! The folder that is opened is often no repository itself, but holds several. One may also be inside another one, and be
//! ignored by it. So ignored folders are looked at, too, except where nobody keeps a repository of their own.

use std::{
    ffi::OsStr,
    fs, io,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use async_trait::async_trait;

use crate::{
    processes::{Process, SignsOfLife},
    state::SharedState,
    threads::blocking,
};

use super::Project;

/// Holds what was downloaded or built.
const NEVER_LOOKED_AT: [&str; 2] = ["node_modules", "target"];

/// The process. It tells the project what it finds, and selects the first one unless one of them is selected.
pub struct FindRepositories {
    pub project: Arc<Project>,
    pub state: SharedState,
}

#[async_trait]
impl Process for FindRepositories {
    fn name(&self) -> &'static str {
        "Git repositories"
    }

    /// For one folder. A disk in the network can be slow.
    fn patience(&self) -> Option<Duration> {
        Some(Duration::from_secs(30))
    }

    async fn run(&self, signs: SignsOfLife) -> Result<(), String> {
        let mut found = Vec::new();
        let mut left = vec![self.project.folder.clone()];
        while let Some(folder) = left.pop() {
            // Each folder on its own, so that the process can be stopped between two.
            let looked_at = blocking({
                let folder = folder.clone();
                move || Ok(look_at(&folder))
            });
            match looked_at.await? {
                Ok(inside) => {
                    left.extend(inside.folders);
                    if inside.is_repository {
                        found.push(folder);
                        found.sort();
                        self.project.repositories.send_replace(found.clone());
                    }
                }
                // The project itself must be readable. A folder in it may belong to someone else, or be gone by now.
                Err(why) if folder == self.project.folder => return Err(why.to_string()),
                Err(_) => {}
            }
            signs.tell(format!("{} found", found.len()));
        }
        self.state.change(|state| {
            let selected = state.repository.take();
            let selected = selected.filter(|selected| found.contains(selected));
            state.repository = selected.or_else(|| found.first().cloned());
        });
        // Repositories that are gone since the last time.
        self.project.repositories.send_replace(found);
        Ok(())
    }
}

struct Inside {
    is_repository: bool,
    folders: Vec<PathBuf>,
}

fn look_at(folder: &Path) -> io::Result<Inside> {
    let mut inside = Inside {
        is_repository: false,
        folders: Vec::new(),
    };
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let name = entry.file_name();
        if name == ".git" {
            // A file in a worktree or a submodule.
            inside.is_repository = true;
        } else if entry.file_type()?.is_dir() && may_hold_one(&name) {
            // A link is no folder here, so there are no circles.
            inside.folders.push(entry.path());
        }
    }
    Ok(inside)
}

fn may_hold_one(name: &OsStr) -> bool {
    let is_hidden = name.as_encoded_bytes().starts_with(b".");
    !is_hidden && !NEVER_LOOKED_AT.iter().any(|never| name == *never)
}
