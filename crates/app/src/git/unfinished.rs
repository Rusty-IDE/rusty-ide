//! Puts commits together: pull, merge and rebase. When that does not work by itself, it stays unfinished until the user has solved
//! the conflicts, or gives up.
//!
//! Git leaves files behind in the meantime. They are looked at, so it does not matter who has begun it.

use std::path::Path;

use super::GitProgram;

/// What Git is in the middle of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unfinished {
    Merge,
    Rebase,
    CherryPick,
    Revert,
}

impl Unfinished {
    /// What this folder of Git says.
    pub(super) fn find(git_folder: &Path) -> Option<Self> {
        let is_there = |name: &str| git_folder.join(name).exists();
        // Mails with changes use the same folder, but nobody else here does.
        let is_rebase = is_there("rebase-merge")
            || (is_there("rebase-apply") && !is_there("rebase-apply/applying"));
        if is_rebase {
            Some(Self::Rebase)
        } else if is_there("MERGE_HEAD") {
            Some(Self::Merge)
        } else if is_there("CHERRY_PICK_HEAD") {
            Some(Self::CherryPick)
        } else if is_there("REVERT_HEAD") {
            Some(Self::Revert)
        } else {
            None
        }
    }

    /// As Git and its users call it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Merge => "merge",
            Self::Rebase => "rebase",
            Self::CherryPick => "cherry-pick",
            Self::Revert => "revert",
        }
    }
}

impl GitProgram {
    /// Unless the user has set something else, it merges: that changes no commit, and each conflict comes up once.
    pub(super) async fn pull(&self, repository: &Path) -> Result<(), String> {
        let head = self.standing(repository).await?.head;
        let of_branch = format!("branch.{}.rebase", head.label());
        let mut pull = vec!["pull", "--autostash", "--no-edit"];
        let is_set = self.has(repository, "pull.rebase").await
            || self.has(repository, "pull.ff").await
            || self.has(repository, &of_branch).await;
        if !is_set {
            pull.push("--no-rebase");
        }
        self.combine(repository, &pull).await
    }

    /// Whether the user has set this.
    async fn has(&self, repository: &Path, setting: &str) -> bool {
        let get = ["config", "--get", setting];
        self.ask(repository, &get).await.is_ok()
    }

    /// Does what can end with conflicts. What is not committed is put aside meanwhile.
    pub(super) async fn combine(
        &self,
        repository: &Path,
        arguments: &[&str],
    ) -> Result<(), String> {
        match self.work(repository, arguments, &[]).await {
            Err(why) if why.contains("CONFLICT") => {
                Err("Some files could not be merged. They are listed as conflicts.".into())
            }
            Ok(answer) if answer.remarks.contains("autostash resulted in conflicts") => Err(
                "What you had not committed does not fit to what is new. Git also keeps it in its stash.".into(),
            ),
            other => other.map(drop),
        }
    }

    /// Goes on when the conflicts are solved. A rebase can have more of them after that.
    pub(super) async fn finish(&self, repository: &Path) -> Result<(), String> {
        let unfinished = self.unfinished(repository).await?;
        if unfinished == Unfinished::Merge {
            let commit = ["commit", "--quiet", "--no-edit"];
            return self.work(repository, &commit, &[]).await.map(drop);
        }
        let name = unfinished.name();
        match self.combine(repository, &[name, "--continue"]).await {
            // The solution was to change nothing. Then there is no commit to make.
            Err(why) if why.contains("is now empty") || why.contains("nothing to commit") => {
                self.combine(repository, &[name, "--skip"]).await
            }
            done => done,
        }
    }

    pub(super) async fn give_up(&self, repository: &Path) -> Result<(), String> {
        let name = self.unfinished(repository).await?.name();
        self.combine(repository, &[name, "--abort"]).await
    }

    async fn unfinished(&self, repository: &Path) -> Result<Unfinished, String> {
        let unfinished = self.standing(repository).await?.unfinished;
        unfinished.ok_or_else(|| "There is nothing to finish any more.".into())
    }
}
