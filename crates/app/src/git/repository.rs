//! One repository, as its files on the disk describe it.

use std::{
    fs,
    path::{Path, PathBuf},
};

use super::Standing;

/// A folder with a repository.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Repository {
    pub folder: PathBuf,
    pub kind: Kind,
    /// Where Git keeps what it knows. A change in there can change how the repository is.
    pub(super) git_folder: PathBuf,
    /// The same for what several worktrees share. Otherwise it is the `git_folder`.
    pub(super) shared_folder: PathBuf,
    /// How it is. `None` until it was looked at.
    pub standing: Option<Result<Standing, String>>,
}

/// What a repository is to the others.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Plain,
    /// Belongs to the one around it.
    Submodule,
    /// Another place for the files of a repository.
    Worktree,
}

impl Repository {
    /// The one in this folder, if there is one. Folders that are inside of it do not count.
    pub(super) fn at(folder: &Path) -> Option<Self> {
        let named = folder.join(".git");
        let git_folder = if named.is_dir() {
            named.clone()
        } else {
            // A worktree and a submodule have a file that says where it is.
            linked(&named, "gitdir: ")?
        };
        // Git makes this one first, and does not work without it.
        if !git_folder.join("HEAD").exists() {
            return None;
        }
        let shared_folder = linked(&git_folder.join("commondir"), "");
        let kind = if shared_folder.is_some() {
            Kind::Worktree
        } else if git_folder != named && git_folder.iter().any(|part| part == "modules") {
            Kind::Submodule
        } else {
            Kind::Plain
        };
        Some(Self {
            folder: folder.into(),
            kind,
            shared_folder: shared_folder.unwrap_or_else(|| git_folder.clone()),
            git_folder,
            standing: None,
        })
    }

    /// The folders of its worktrees, wherever they are. Some may be gone.
    pub(super) fn worktrees(&self) -> Vec<PathBuf> {
        let known = fs::read_dir(self.shared_folder.join("worktrees"));
        let known = known.into_iter().flatten().flatten();
        let files = known.filter_map(|one| linked(&one.path().join("gitdir"), ""));
        files.filter_map(|git| Some(git.parent()?.into())).collect()
    }

    /// Whether this file says which commits its branches have, or where it stands.
    pub fn is_history(&self, file: &Path) -> bool {
        let says_it = |folder: &PathBuf| {
            let file = file.strip_prefix(folder);
            file.is_ok_and(|file| {
                file.starts_with("refs/heads") || file.ends_with("packed-refs") || file == "HEAD"
            })
        };
        says_it(&self.git_folder) || says_it(&self.shared_folder)
    }

    /// Whether this is the same place, however it is by now.
    pub(super) fn is_same(&self, other: &Self) -> bool {
        self.folder == other.folder && self.git_folder == other.git_folder
    }
}

/// The path in such a file. It may begin at the folder of the file.
fn linked(file: &Path, before: &str) -> Option<PathBuf> {
    let text = fs::read_to_string(file).ok()?;
    let path = file.parent()?.join(text.trim_end().strip_prefix(before)?);
    // The system names changed files by their real path.
    path.canonicalize().ok()
}
