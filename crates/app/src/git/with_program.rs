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
    status, Git, List, ListedFile, Order, Standing,
};

/// More than this is not shown.
const LONGEST: usize = 4 << 20;

const TOO_LONG: &str = "This is too big to show.";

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
    program: Arc<Program>,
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

    /// Unless the user has set something else, it merges: that changes no commit, and each conflict comes up once. What is not
    /// committed is put aside meanwhile.
    async fn pull(&self, repository: &Path) -> Result<(), String> {
        let head = status::read(&self.status(repository).await?.text).head;
        let of_branch = format!("branch.{}.rebase", head.label());
        let mut pull = vec!["pull", "--autostash", "--no-edit"];
        let is_set = self.has(repository, "pull.rebase").await
            || self.has(repository, "pull.ff").await
            || self.has(repository, &of_branch).await;
        if !is_set {
            pull.push("--no-rebase");
        }
        match self.work(repository, &pull, &[]).await {
            Err(why) if why.contains("CONFLICT") => {
                Err("Some files could not be merged. They are listed as conflicts.".into())
            }
            Ok(answer) if answer.remarks.contains("autostash resulted in conflicts") => Err(
                "What you had not committed does not fit to what is new. Git also keeps it in its stash.".into(),
            ),
            other => other.map(drop),
        }
    }

    /// Whether the user has set this.
    async fn has(&self, repository: &Path, setting: &str) -> bool {
        let arguments = ["config", "--get", setting];
        let answer = self.program.run(For::Looking, repository, &arguments, &[]);
        answer.await.is_ok()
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

    async fn work(
        &self,
        repository: &Path,
        arguments: &[&str],
        input: &[u8],
    ) -> Result<Answer, String> {
        let run = self.program.run(For::Working, repository, arguments, input);
        run.await
    }

    async fn status(&self, repository: &Path) -> Result<Answer, String> {
        let arguments = &status::ARGUMENTS;
        let run = self.program.run(For::Looking, repository, arguments, &[]);
        run.await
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
        let answer = self.status(repository).await?;
        Ok(status::read(&answer.text))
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
}
