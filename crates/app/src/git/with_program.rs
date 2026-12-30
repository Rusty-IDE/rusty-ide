//! Works with repositories through the Git program of the user.

use std::{
    ffi::OsString,
    fs::File,
    io::Read as _,
    path::{Path, PathBuf},
    sync::Arc,
};

use async_trait::async_trait;

use crate::{changes::patch, threads::blocking, Threads};

use super::{
    program::{Answer, For, Program},
    repository::Repository,
    status, Branch, Commit, Conflict, Git, List, ListedFile, Moment, OldFile, Order, Standing,
    Unfinished,
};

/// More than this is not shown.
pub(super) const LONGEST: usize = 4 << 20;

pub(super) const TOO_LONG: &str = "This is too big to show.";

/// Reads names from the input, because a command line has a longest length.
const NAMES_FROM_INPUT: [&str; 2] = ["--pathspec-from-file=-", "--pathspec-file-nul"];

/// What Git shows comes from Git, and not from a program that the repository names.
const DIFF: [&str; 6] = [
    "-c",
    "core.quotePath=false",
    "diff",
    "--no-color",
    "--no-ext-diff",
    "--no-textconv",
];

/// See the module. Cheap to share.
#[derive(Clone)]
pub struct GitProgram {
    pub(super) program: Arc<Program>,
    /// An order goes on when nobody waits for it any more. Stopping in the middle could damage the repository.
    threads: Threads,
}

impl GitProgram {
    /// `search_path` is where programs are. `None` for the same places as the app.
    pub fn new(search_path: Option<OsString>, threads: Threads) -> Self {
        Self {
            program: Arc::new(Program::new(search_path)),
            threads,
        }
    }

    async fn show(&self, repository: &Path, file: ListedFile) -> Result<String, String> {
        if file.list == List::New {
            let path = repository.join(&file.path);
            return blocking(move || new_file(&file.path, &path)).await;
        }
        let names: Vec<_> = file.names().collect();
        let mut arguments = DIFF.to_vec();
        match file.list {
            List::Staged => arguments.push("--cached"),
            // Otherwise Git compares it with both sides at once.
            List::Conflicts => arguments.push("HEAD"),
            _ => {}
        }
        arguments.push("--");
        arguments.extend(names.iter().map(String::as_str));
        let looking = self
            .program
            .run(For::Looking, repository, &arguments, &[])
            .await?;
        if looking.text.len() > LONGEST {
            return Err(TOO_LONG.into());
        }
        Ok(String::from_utf8_lossy(&looking.text).into_owned())
    }

    async fn obey(&self, repository: &Path, order: Order) -> Result<(), String> {
        match order {
            Order::Stage(files) => self.with(repository, &["add", "--all"], &files).await,
            // This also works before the first commit.
            Order::Unstage(files) => self.with(repository, &["reset", "--quiet"], &files).await,
            Order::Discard(files) => {
                let restore = ["restore", "--worktree"];
                self.with(repository, &restore, &files).await
            }
            Order::Commit { message, with } => {
                if !with.is_empty() {
                    self.with(repository, &["add", "--all"], &with).await?;
                }
                let commit = ["commit", "--quiet", "--file=-"];
                self.work(repository, &commit, message.as_bytes()).await?;
                Ok(())
            }
            Order::Fetch => self.work(repository, &["fetch"], &[]).await.map(drop),
            Order::Pull => self.pull(repository).await,
            Order::Push => self.push(repository).await,
            other => self.obey_about_branches(repository, other).await,
        }
    }

    async fn obey_about_branches(&self, repository: &Path, order: Order) -> Result<(), String> {
        let work = async |arguments: &[&str]| self.work(repository, arguments, &[]).await.map(drop);
        match order {
            Order::Switch(branch) => self.switch(repository, &branch).await,
            Order::Create(name) => work(&["switch", "--create", &name]).await,
            Order::Delete(name) => work(&["branch", "--delete", "--force", &name]).await,
            Order::Merge(name) => {
                let merge = ["merge", "--autostash", "--no-edit", &name];
                self.combine(repository, &merge).await
            }
            Order::Rebase(name) => {
                let rebase = ["rebase", "--autostash", &name];
                self.combine(repository, &rebase).await
            }
            Order::Solve { path, solution } => self.solve(repository, path, solution).await,
            Order::Revert(commit) => self.revert(repository, &commit).await,
            Order::Reset { commit, undone } => self.reset(repository, &commit, undone).await,
            Order::Finish => self.finish(repository).await,
            Order::GiveUp => self.give_up(repository).await,
            // The others were done already.
            _ => Ok(()),
        }
    }

    /// Does something with files.
    async fn with(
        &self,
        repository: &Path,
        command: &[&str],
        files: &[ListedFile],
    ) -> Result<(), String> {
        let arguments = [command, &NAMES_FROM_INPUT].concat();
        let names: Vec<_> = files.iter().flat_map(ListedFile::names).collect();
        let names = names.join("\0");
        self.work(repository, &arguments, names.as_bytes()).await?;
        Ok(())
    }

    async fn push(&self, repository: &Path) -> Result<(), String> {
        match self.work(repository, &["push"], &[]).await {
            Err(why) if why.contains("has no upstream branch") => {}
            other => return other.map(drop),
        }
        let remotes = self.work(repository, &["remote"], &[]).await?;
        let remotes = String::from_utf8_lossy(&remotes.text).into_owned();
        // Most have only one.
        let first = remotes.lines().next().unwrap_or("origin");
        let remote = remotes.lines().find(|name| *name == "origin");
        let push = ["push", "--set-upstream", remote.unwrap_or(first), "HEAD"];
        self.work(repository, &push, &[]).await.map(drop)
    }

    pub(super) async fn work(
        &self,
        repository: &Path,
        arguments: &[&str],
        input: &[u8],
    ) -> Result<Answer, String> {
        let run = self.program.run(For::Working, repository, arguments, input);
        run.await
    }

    pub(super) async fn standing(&self, repository: &Path) -> Result<Standing, String> {
        let arguments = &status::ARGUMENTS;
        let run = self.program.run(For::Looking, repository, arguments, &[]);
        let mut standing = status::read(&run.await?.text);
        let folder = repository.to_owned();
        let unfinished = blocking(move || {
            let git = Repository::at(&folder).map(|one| one.git_folder);
            Ok(git.and_then(|git| Unfinished::find(&git)))
        });
        standing.unfinished = unfinished.await?;
        Ok(standing)
    }
}

/// All lines of a file that Git does not know.
fn new_file(name: &str, path: &Path) -> Result<String, String> {
    let mut content = Vec::new();
    let file = File::open(path).map_err(|why| why.to_string())?;
    let mut start = file.take(LONGEST as u64 + 1);
    start
        .read_to_end(&mut content)
        .map_err(|why| why.to_string())?;
    if content.len() > LONGEST {
        return Err(TOO_LONG.into());
    }
    Ok(patch(name, None, Some(&content)))
}

#[async_trait]
impl Git for GitProgram {
    async fn look(&self, repository: &Path) -> Result<Standing, String> {
        self.standing(repository).await
    }

    async fn lines(&self, repository: &Path, file: &ListedFile) -> Result<String, String> {
        let (git, repository, file) = (self.clone(), PathBuf::from(repository), file.clone());
        let show = async move { git.show(&repository, file).await };
        self.threads.run(show).await
    }

    async fn run(&self, repository: &Path, order: Order) -> Result<(), String> {
        let (git, repository) = (self.clone(), PathBuf::from(repository));
        let obey = async move { git.obey(&repository, order).await };
        self.threads.run(obey).await
    }

    async fn branches(&self, repository: &Path) -> Result<Vec<Branch>, String> {
        let (git, repository) = (self.clone(), PathBuf::from(repository));
        let list = async move { git.list_branches(&repository).await };
        self.threads.run(list).await
    }

    async fn commits(
        &self,
        repository: &Path,
        branch: Option<&str>,
        most: usize,
    ) -> Result<Vec<Commit>, String> {
        let (git, repository) = (self.clone(), PathBuf::from(repository));
        let branch = branch.map(ToOwned::to_owned);
        let list = async move {
            let branch = branch.as_deref();
            git.list_commits(&repository, branch, most).await
        };
        self.threads.run(list).await
    }

    async fn commit(&self, repository: &Path, id: &str) -> Result<String, String> {
        let (git, repository, id) = (self.clone(), PathBuf::from(repository), id.to_owned());
        let show = async move { git.lines_of(&repository, &id).await };
        self.threads.run(show).await
    }

    async fn committed(&self, repository: &Path, path: &str) -> Result<Option<Vec<u8>>, String> {
        let (git, repository, path) = (self.clone(), PathBuf::from(repository), path.to_owned());
        let show = async move { git.version(&repository, &path, "HEAD").await };
        self.threads.run(show).await
    }

    // The process that asks for the past must be able to stop, so these do not go on without it.
    async fn moments(&self, repository: &Path) -> Result<Vec<Moment>, String> {
        self.list_moments(repository).await
    }

    async fn files_at(&self, repository: &Path, commit: &str) -> Result<Vec<OldFile>, String> {
        self.list_files_at(repository, commit).await
    }

    async fn contents(&self, repository: &Path, names: &[&str]) -> Result<Vec<Vec<u8>>, String> {
        self.read_contents(repository, names).await
    }

    async fn conflict(&self, repository: &Path, path: &str) -> Result<Option<Conflict>, String> {
        let (git, repository, path) = (self.clone(), PathBuf::from(repository), path.to_owned());
        let find = async move { git.find_conflict(&repository, &path).await };
        self.threads.run(find).await
    }
}
