//! Files that Git could not merge.
//!
//! Git keeps the versions of both sides, and merges them once more here. So what fits together is known, and the user decides only
//! about the rest. The file itself, with the marks that Git puts into it, is not needed for that.

use std::{
    fs,
    path::{Path, PathBuf},
};

use tempfile::TempDir;

use crate::{
    files::{edited, written},
    threads::blocking,
};

use super::{
    parts::{self, Part},
    program::For,
    repository::Repository,
    GitProgram, Unfinished,
};

/// Longer texts are only taken as a whole.
const LONGEST: usize = 4 << 20;

/// A file with a conflict.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conflict {
    /// What the user has made.
    pub yours: Side,
    /// What comes from somewhere else.
    pub theirs: Side,
    /// The text, from the beginning to the end. `None` when one side has to be taken as a whole: for something like a picture, or
    /// when the file is deleted on one side.
    pub parts: Option<Vec<Part>>,
    /// The marks of Git are not in the file any more, so somebody has worked on it.
    pub is_edited: bool,
}

/// One of the two.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Side {
    /// Such as the name of a branch.
    pub name: String,
    /// Whether the file is still there.
    pub has_file: bool,
}

/// How a conflict is solved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Solution {
    /// The whole file as it is on this side. When it was deleted there, it is deleted.
    Yours,
    Theirs,
    /// This is the new text.
    Text(String),
}

/// How Git calls the versions: 1 is what both began with. In a rebase Git puts the commits of the user on top of the others, so
/// there the user is the other side.
fn stages(unfinished: Option<Unfinished>) -> (&'static str, &'static str) {
    match unfinished {
        Some(Unfinished::Rebase) => (":3", ":2"),
        _ => (":2", ":3"),
    }
}

impl GitProgram {
    /// `None` when the file has no conflict any more.
    pub(super) async fn find_conflict(
        &self,
        repository: &Path,
        path: &str,
    ) -> Result<Option<Conflict>, String> {
        let name = format!(":(literal){path}");
        let unmerged = ["ls-files", "--unmerged", "-z", "--", &name];
        let unmerged = self.ask(repository, &unmerged).await?;
        if unmerged.is_empty() {
            return Ok(None);
        }
        let unfinished = self.standing(repository).await?.unfinished;
        let (yours, theirs) = stages(unfinished);
        let old = self.version(repository, path, ":1").await?;
        let mine = self.version(repository, path, yours).await?;
        let other = self.version(repository, path, theirs).await?;
        let (names, file) = (
            self.names(repository, unfinished).await?,
            repository.join(path),
        );
        let is_edited = blocking(move || {
            let text = fs::read(file).unwrap_or_default();
            Ok(!String::from_utf8_lossy(&text).contains("<<<<<<< "))
        });
        let side = |name, version: &Option<_>| Side {
            name,
            has_file: version.is_some(),
        };
        Ok(Some(Conflict {
            yours: side(names.0, &mine),
            theirs: side(names.1, &other),
            is_edited: is_edited.await?,
            parts: match (mine, other) {
                (Some(mine), Some(other)) => {
                    self.merge(repository, [old.unwrap_or_default(), mine, other])
                        .await?
                }
                _ => None,
            },
        }))
    }

    /// The file in a commit or on one side, as it would be on the disk. `None` when it is not there.
    pub(super) async fn version(
        &self,
        repository: &Path,
        path: &str,
        of: &str,
    ) -> Result<Option<Vec<u8>>, String> {
        let name = format!("{of}:{path}");
        let is_there = ["rev-parse", "--verify", "--quiet", &name];
        if self.ask(repository, &is_there).await.is_err() {
            return Ok(None);
        }
        let show = ["cat-file", "--filters", &name];
        let show = self.program.run(For::Looking, repository, &show, &[]);
        Ok(Some(show.await?.text))
    }

    /// Merges the old text and that of both sides. `None` when they are no texts.
    async fn merge(
        &self,
        repository: &Path,
        versions: [Vec<u8>; 3],
    ) -> Result<Option<Vec<Part>>, String> {
        let is_text = |text: &Vec<u8>| {
            text.len() <= LONGEST && !text.contains(&0) && str::from_utf8(text).is_ok()
        };
        if !versions.iter().all(is_text) {
            return Ok(None);
        }
        // Git takes only files. They are deleted with the folder.
        let (_folder, [old, yours, theirs]) = blocking(move || save(&versions)).await?;
        let size = format!("--marker-size={}", parts::MARK);
        let arguments = [
            "-c",
            "merge.conflictStyle=merge",
            "merge-file",
            "--stdout",
            &size,
            &yours,
            &old,
            &theirs,
        ];
        let merged = self.program.count(repository, &arguments).await?;
        Ok(Some(parts::read(&edited(merged).0)))
    }

    /// What the user knows both sides as.
    async fn names(
        &self,
        repository: &Path,
        unfinished: Option<Unfinished>,
    ) -> Result<(String, String), String> {
        let branch = self.standing(repository).await?.head.label().to_owned();
        let Some(unfinished) = unfinished else {
            return Ok((branch, "what was put aside".into()));
        };
        let theirs = match unfinished {
            Unfinished::Merge => self.name_of(repository, "MERGE_HEAD").await,
            Unfinished::CherryPick => self.name_of(repository, "CHERRY_PICK_HEAD").await,
            Unfinished::Revert => {
                format!("without {}", self.name_of(repository, "REVERT_HEAD").await)
            }
            Unfinished::Rebase => return Ok(self.names_in_rebase(repository, branch).await),
        };
        Ok((branch, theirs))
    }

    /// Git is on no branch then, but remembers which one it was.
    async fn names_in_rebase(&self, repository: &Path, commit: String) -> (String, String) {
        let folder = Repository::at(repository).map(|one| one.git_folder);
        let read = |name: &str| {
            let folders = ["rebase-merge", "rebase-apply"].into_iter();
            let mut files = folders.filter_map(|one| Some(folder.as_ref()?.join(one).join(name)));
            files.find_map(|file| fs::read_to_string(file).ok())
        };
        let yours = read("head-name").unwrap_or(commit);
        let yours = yours.trim().trim_start_matches("refs/heads/").to_owned();
        let onto = read("onto").unwrap_or_else(|| "HEAD".into());
        (yours, self.name_of(repository, onto.trim()).await)
    }

    /// A branch at this commit, or the short name of the commit.
    async fn name_of(&self, repository: &Path, commit: &str) -> String {
        let points = format!("--points-at={commit}");
        let branches = [
            "for-each-ref",
            "--format=%(refname:short)",
            &points,
            "refs/heads",
            "refs/remotes",
        ];
        let branches = self.ask(repository, &branches).await.unwrap_or_default();
        if let Some(branch) = branches.lines().next() {
            return branch.into();
        }
        let short = ["rev-parse", "--short", commit];
        let short = self.ask(repository, &short).await;
        short.map_or(commit.into(), |name| name.trim().into())
    }

    pub(super) async fn solve(
        &self,
        repository: &Path,
        path: String,
        solution: Solution,
    ) -> Result<(), String> {
        let (yours, theirs) = stages(self.standing(repository).await?.unfinished);
        let name = format!(":(literal){path}");
        let stage = match solution {
            Solution::Yours => yours,
            Solution::Theirs => theirs,
            Solution::Text(text) => {
                // Its lines end as those of the user. The marks of Git can end differently.
                let before = self.version(repository, &path, yours).await?;
                let before = before.unwrap_or_default();
                let (_, ends) = edited(String::from_utf8_lossy(&before).into_owned());
                let (file, text) = (repository.join(&path), written(&text, ends));
                blocking(move || fs::write(file, text).map_err(|why| why.to_string())).await?;
                return self
                    .work(repository, &["add", "--", &name], &[])
                    .await
                    .map(drop);
            }
        };
        if self.version(repository, &path, stage).await?.is_none() {
            let remove = ["rm", "--force", "--quiet", "--", &name];
            return self.work(repository, &remove, &[]).await.map(drop);
        }
        let side = if stage == ":2" { "--ours" } else { "--theirs" };
        self.work(repository, &["checkout", side, "--", &name], &[])
            .await?;
        self.work(repository, &["add", "--", &name], &[])
            .await
            .map(drop)
    }
}

/// Puts each text into a file, and tells where they are.
fn save(versions: &[Vec<u8>; 3]) -> Result<(TempDir, [String; 3]), String> {
    let folder = tempfile::tempdir().map_err(|why| why.to_string())?;
    let files = ["old", "yours", "theirs"].map(|name| folder.path().join(name));
    for (file, text) in files.iter().zip(versions) {
        fs::write(file, text).map_err(|why| why.to_string())?;
    }
    let files = files.map(|file: PathBuf| file.display().to_string());
    Ok((folder, files))
}
