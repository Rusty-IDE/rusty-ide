//! Makes real repositories.

use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use tempfile::TempDir;

/// Runs Git as somebody without settings.
pub fn git(folder: &Path, arguments: &str) {
    let mut git = Command::new("git");
    git.current_dir(folder).args(arguments.split(' '));
    for (name, value) in [
        ("GIT_CONFIG_GLOBAL", "/dev/null"),
        ("GIT_CONFIG_SYSTEM", "/dev/null"),
        ("GIT_AUTHOR_NAME", "a"),
        ("GIT_AUTHOR_EMAIL", "a@a"),
        ("GIT_COMMITTER_NAME", "a"),
        ("GIT_COMMITTER_EMAIL", "a@a"),
    ] {
        git.env(name, value);
    }
    let output = git.output().unwrap();
    let is_conflict = arguments.starts_with("merge");
    assert!(output.status.success() || is_conflict, "{output:?}");
}

/// A repository with one commit, which has the file `a.txt`.
pub fn make(folder: &Path) {
    fs::create_dir_all(folder).unwrap();
    git(folder, "init -q -b main");
    fs::write(folder.join("a.txt"), "one\n").unwrap();
    git(folder, "add .");
    git(folder, "commit -q -m first");
}

/// The real path of an empty folder.
pub fn empty() -> (TempDir, PathBuf) {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().canonicalize().unwrap();
    (folder, path)
}
