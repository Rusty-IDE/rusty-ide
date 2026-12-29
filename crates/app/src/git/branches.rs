//! The branches of a repository, and going from one to another.
//!
//! What is not committed belongs to the branch on which it was made. So it is put into the stash of Git before the user goes to
//! another branch, and taken out when they come back. The first Rusty used the same names there, so it also finds those.

use std::{fs, path::Path};

use super::{program::For, GitProgram, Head, Standing};

/// What Rusty calls its entries in the stash. The name of the branch follows.
const PUT_ASIDE: &str = "rusty-smart-switch:";

/// Rusty makes this file itself, and needs it on every branch. The stash takes it along when it is not committed.
const OUR_FILE: &str = ".rusty/.gitignore";

/// A branch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Branch {
    /// Such as `main`, or `origin/main` on the other side.
    pub name: String,
    pub is_here: bool,
    /// Whether it has commits that the current branch does not have.
    pub has_more: bool,
}

impl GitProgram {
    /// Those that are here come first, and of these the ones that were used last.
    pub(super) async fn list_branches(&self, repository: &Path) -> Result<Vec<Branch>, String> {
        let all = self.references(repository, &[]).await?;
        // There may be no commit yet.
        let more = self.references(repository, &["--no-merged=HEAD"]).await;
        let more = more.unwrap_or_default();
        let branches = all.iter().filter_map(|reference| {
            let here = reference.strip_prefix("refs/heads/");
            let name = here.or_else(|| reference.strip_prefix("refs/remotes/"))?;
            // It only says which branch is the usual one there.
            let is_real = here.is_some() || !name.ends_with("/HEAD");
            is_real.then(|| Branch {
                name: name.into(),
                is_here: here.is_some(),
                has_more: more.contains(reference),
            })
        });
        let mut branches: Vec<_> = branches.collect();
        branches.sort_by_key(|branch| !branch.is_here);
        Ok(branches)
    }

    async fn references(&self, repository: &Path, only: &[&str]) -> Result<Vec<String>, String> {
        let mut arguments = vec![
            "for-each-ref",
            "--sort=-committerdate",
            "--format=%(refname)",
        ];
        arguments.extend(only);
        arguments.extend(["refs/heads", "refs/remotes"]);
        let answer = self.ask(repository, &arguments).await?;
        Ok(answer.lines().map(Into::into).collect())
    }

    pub(super) async fn switch(&self, repository: &Path, to: &Branch) -> Result<(), String> {
        let standing = self.standing(repository).await?;
        if standing.unfinished.is_some() || standing.conflicts > 0 {
            return Err("Solve the conflicts and finish what is going on first.".into());
        }
        let name = self.name_here(repository, to).await?;
        if standing.head == Head::Branch(name.clone()) {
            return Ok(());
        }
        let file = repository.join(OUR_FILE);
        let ours = fs::read(&file).ok();
        let done = self.leave(repository, &standing, (&name, to)).await;
        if let Some(text) = ours.filter(|_| !file.exists()) {
            // Without it only some more files are listed.
            fs::write(file, text).ok();
        }
        done
    }

    /// Puts aside what is not committed, goes to the branch with this name, and brings back what waits there.
    async fn leave(
        &self,
        repository: &Path,
        standing: &Standing,
        (name, to): (&str, &Branch),
    ) -> Result<(), String> {
        let is_aside = self.put_aside(repository, standing).await?;
        let switch = if self.has_branch(repository, name).await {
            ["switch", "--no-guess", name]
        } else {
            ["switch", "--track", &to.name]
        };
        if let Err(why) = self.work(repository, &switch, &[]).await {
            // The user is still here, so this belongs here.
            if is_aside {
                self.bring_back(repository, standing.head.label()).await?;
            }
            return Err(why);
        }
        self.bring_back(repository, name).await
    }

    /// The branch that belongs to one on the other side has its name without that of the other side.
    async fn name_here(&self, repository: &Path, branch: &Branch) -> Result<String, String> {
        if branch.is_here {
            return Ok(branch.name.clone());
        }
        let sides = self.ask(repository, &["remote"]).await?;
        let mut names = sides
            .lines()
            .filter_map(|side| branch.name.strip_prefix(side)?.strip_prefix('/'));
        let name = names.next();
        name.map(Into::into)
            .ok_or_else(|| format!("{} is no branch of the other side.", branch.name))
    }

    async fn has_branch(&self, repository: &Path, name: &str) -> bool {
        let reference = format!("refs/heads/{name}");
        let arguments = ["show-ref", "--verify", "--quiet", &reference];
        self.ask(repository, &arguments).await.is_ok()
    }

    /// Whether there was something to put aside.
    async fn put_aside(&self, repository: &Path, standing: &Standing) -> Result<bool, String> {
        if standing.changed == 0 {
            return Ok(false);
        }
        let name = format!("{PUT_ASIDE}{}", standing.head.label());
        let stash = ["stash", "push", "--include-untracked", "--message", &name];
        self.work(repository, &stash, &[]).await?;
        Ok(true)
    }

    async fn bring_back(&self, repository: &Path, branch: &str) -> Result<(), String> {
        let list = ["stash", "list", "--format=%gd%x09%s"];
        let all = self.ask(repository, &list).await?;
        let name = format!("{PUT_ASIDE}{branch}");
        // The newest one is the first.
        let mut all = all.lines().filter_map(|line| line.split_once('\t'));
        let Some((entry, _)) = all.find(|(_, title)| title.ends_with(&name)) else {
            return Ok(());
        };
        // It would be in the way of the same one in the stash.
        let ours = format!("{entry}^3:{OUR_FILE}");
        if self
            .ask(repository, &["rev-parse", "--verify", "--quiet", &ours])
            .await
            .is_ok()
        {
            fs::remove_file(repository.join(OUR_FILE)).ok();
        }
        // What was staged is staged again, if that is possible.
        let pop = ["stash", "pop", "--quiet", "--index", entry];
        if self.work(repository, &pop, &[]).await.is_ok() {
            return Ok(());
        }
        let pop = ["stash", "pop", "--quiet", entry];
        let done = self.work(repository, &pop, &[]).await;
        done.map(drop).map_err(|why| {
            format!("What you had not committed on {branch} does not fit any more. It is still in the stash of Git.\n{why}")
        })
    }

    /// What Git says without changing anything.
    pub(super) async fn ask(
        &self,
        repository: &Path,
        arguments: &[&str],
    ) -> Result<String, String> {
        let answer = self.program.run(For::Looking, repository, arguments, &[]);
        let answer = answer.await?;
        Ok(String::from_utf8_lossy(&answer.text).into_owned())
    }
}
