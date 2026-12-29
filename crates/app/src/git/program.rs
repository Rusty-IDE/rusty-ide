//! Asks the Git program of the user.

use std::{
    ffi::OsString,
    io::ErrorKind,
    path::Path,
    process::{Output, Stdio},
    sync::OnceLock,
    time::Duration,
};

use async_trait::async_trait;
use tokio::{process::Command, time::timeout};

use super::{status, Git, Standing};

/// What tells the program to work in another repository than that of its folder.
const OF_ANOTHER: [&str; 4] = [
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_INDEX_FILE",
    "GIT_COMMON_DIR",
];

/// For everything that only looks.
const LONGEST_LOOK: Duration = Duration::from_secs(30);

const MISSING: &str =
    "Git is not installed, or Rusty does not find it. Install it, and open the project again.";

/// The Git of the user.
pub struct GitProgram {
    /// Where programs are. `None` for the same places as the app.
    search_path: Option<OsString>,
    /// Is set when there is no Git. A Mac without it asks the user to install it each time it is started, so this happens once.
    is_missing: OnceLock<()>,
}

impl GitProgram {
    /// It is found when it is first needed.
    pub fn new(search_path: Option<OsString>) -> Self {
        Self {
            search_path,
            is_missing: OnceLock::new(),
        }
    }

    /// Runs it without changing anything. The error is what Git says.
    async fn looks(&self, folder: &Path, arguments: &[&str]) -> Result<Vec<u8>, String> {
        if self.is_missing.get().is_some() {
            return Err(MISSING.into());
        }
        // Otherwise this looks as if the program was missing.
        if !folder.is_dir() {
            return Err("The folder is gone.".into());
        }
        let output = timeout(LONGEST_LOOK, self.command(folder, arguments).output());
        let output = output
            .await
            .map_err(|_| "Git takes too long to look at this repository.")?;
        match output {
            Ok(Output { status, stdout, .. }) if status.success() => Ok(stdout),
            Ok(Output { stderr, .. }) => {
                let why = String::from_utf8_lossy(&stderr);
                // This is what a Mac without the developer tools has instead of Git.
                if why.contains("xcode-select") {
                    return Err(self.missing());
                }
                Err(why.trim().trim_start_matches("fatal: ").into())
            }
            Err(why) if why.kind() == ErrorKind::NotFound => Err(self.missing()),
            Err(why) => Err(format!("Git does not start: {why}")),
        }
    }

    fn missing(&self) -> String {
        self.is_missing.get_or_init(|| ());
        MISSING.into()
    }

    fn command(&self, folder: &Path, arguments: &[&str]) -> Command {
        let mut git = Command::new("git");
        // A repository can name a program that Git starts to look at it. It may come from someone else.
        git.args(["-c", "core.fsmonitor=false"]);
        git.args(arguments).current_dir(folder);
        if let Some(path) = &self.search_path {
            git.env("PATH", path);
        }
        for name in OF_ANOTHER {
            git.env_remove(name);
        }
        // Git may save what it learned while looking. That would be a change to look at again, without an end.
        git.env("GIT_OPTIONAL_LOCKS", "0");
        git.env("GIT_TERMINAL_PROMPT", "0");
        // Its messages are looked at, too.
        git.env("LC_ALL", "C");
        git.stdin(Stdio::null()).kill_on_drop(true);
        git
    }
}

#[async_trait]
impl Git for GitProgram {
    async fn look(&self, repository: &Path) -> Result<Standing, String> {
        self.looks(repository, &status::ARGUMENTS)
            .await
            .map(|answer| status::read(&answer))
    }
}
