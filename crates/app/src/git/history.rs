//! The commits of a branch, and going back to one of them.

use std::{collections::HashSet, path::Path};

use super::{
    program::For,
    with_program::{LONGEST, TOO_LONG},
    GitProgram,
};

/// What Git tells about each commit. The parts end with a zero, and so does the commit.
const PARTS: &str = "--format=%H%x00%an%x00%ar%x00%ad%x00%D%x00%B";
const COUNT_OF_PARTS: usize = 6;

/// A commit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Commit {
    pub id: String,
    pub author: String,
    /// Such as `3 days ago`.
    pub age: String,
    /// The day and the time here.
    pub time: String,
    /// The branches and tags that are at this commit.
    pub names: Vec<String>,
    /// The first line is the title.
    pub message: String,
    /// Whether no other side is known to have it.
    pub is_only_here: bool,
}

impl Commit {
    pub fn title(&self) -> &str {
        self.message.lines().next().unwrap_or_default()
    }

    /// How people call it.
    pub fn short_id(&self) -> &str {
        self.id.get(..8).unwrap_or(&self.id)
    }
}

/// What becomes of the changes in commits that leave the branch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Undone {
    /// They stay in the files, and are staged.
    Kept,
    /// The files are as they were. What is not committed stays, and when that is not possible, nothing happens.
    Dropped,
}

impl GitProgram {
    /// The newest commits come first. Without a branch it is what the repository is on.
    pub(super) async fn list_commits(
        &self,
        repository: &Path,
        branch: Option<&str>,
        most: usize,
    ) -> Result<Vec<Commit>, String> {
        let (from, most) = (branch.unwrap_or("HEAD"), format!("--max-count={most}"));
        let log = [
            "log",
            "-z",
            "--no-show-signature",
            "--date=format-local:%Y-%m-%d %H:%M",
            PARTS,
            &most,
            from,
            "--",
        ];
        let all = self.ask(repository, &log).await?;
        let only_here = ["rev-list", &most, from, "--not", "--remotes", "--"];
        let only_here = self.ask(repository, &only_here).await?;
        let only_here: HashSet<_> = only_here.lines().collect();
        let parts: Vec<_> = all.split('\0').collect();
        let commits = parts.as_chunks::<COUNT_OF_PARTS>().0;
        let commits = commits.iter().map(|parts| Commit {
            id: parts[0].into(),
            author: parts[1].into(),
            age: parts[2].into(),
            time: parts[3].into(),
            names: names(parts[4]),
            message: parts[5].trim_end().into(),
            is_only_here: only_here.contains(parts[0]),
        });
        Ok(commits.collect())
    }

    /// What a commit has changed. For a merge that is what it brought into the branch.
    pub(super) async fn lines_of(&self, repository: &Path, commit: &str) -> Result<String, String> {
        let log = [
            "-c",
            "core.quotePath=false",
            "log",
            "--max-count=1",
            "--first-parent",
            "-m",
            "--root",
            "--patch",
            "--format=",
            "--no-show-signature",
            "--no-color",
            "--no-ext-diff",
            "--no-textconv",
            commit,
            "--",
        ];
        let answer = self.program.run(For::Looking, repository, &log, &[]);
        let text = answer.await?.text;
        if text.len() > LONGEST {
            return Err(TOO_LONG.into());
        }
        Ok(String::from_utf8_lossy(&text).into_owned())
    }

    /// Makes a commit that does the opposite.
    pub(super) async fn revert(&self, repository: &Path, commit: &str) -> Result<(), String> {
        self.standing(repository).await?.is_free()?;
        let second = format!("{commit}^2");
        let is_merge = ["rev-parse", "--verify", "--quiet", &second];
        let mut revert = vec!["revert", "--no-edit"];
        if self.ask(repository, &is_merge).await.is_ok() {
            // What it brought into the branch.
            revert.push("--mainline=1");
        }
        revert.push(commit);
        self.combine(repository, &revert).await
    }

    /// Lets all commits after this one leave the branch.
    pub(super) async fn reset(
        &self,
        repository: &Path,
        commit: &str,
        undone: Undone,
    ) -> Result<(), String> {
        self.standing(repository).await?.is_free()?;
        let how = match undone {
            Undone::Kept => "--soft",
            Undone::Dropped => "--keep",
        };
        self.work(repository, &["reset", how, commit, "--"], &[])
            .await
            .map(drop)
    }
}

/// Takes them out of something like `HEAD -> main, tag: v1, origin/main`.
fn names(listed: &str) -> Vec<String> {
    let names = listed.split(", ").map(|name| {
        let name = name.strip_prefix("HEAD -> ").unwrap_or(name);
        name.strip_prefix("tag: ").unwrap_or(name)
    });
    let real = names.filter(|name| !name.is_empty() && *name != "HEAD" && !name.ends_with("/HEAD"));
    real.map(Into::into).collect()
}
