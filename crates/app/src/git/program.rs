//! Runs the Git program of the user.

use std::{
    ffi::OsString,
    io::ErrorKind,
    path::Path,
    process::{Output, Stdio},
    sync::OnceLock,
    time::Duration,
};

use tokio::{
    io::AsyncWriteExt as _,
    process::{Child, Command},
    time::timeout,
};

/// What tells the program to work in another repository than that of its folder.
const OF_ANOTHER: [&str; 4] = [
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_INDEX_FILE",
    "GIT_COMMON_DIR",
];

const MISSING: &str =
    "Git is not installed, or Rusty does not find it. Install it, and open the project again.";

/// The program, wherever it is.
pub struct Program {
    /// Where programs are. `None` for the same places as the app.
    search_path: Option<OsString>,
    /// Is set when there is no Git. A Mac without it asks the user to install it each time it is started, so this happens once.
    is_missing: OnceLock<()>,
}

/// What Git is started for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum For {
    /// It changes nothing.
    Looking,
    /// It does what the user wants. That can take long, because of the network or a check before a commit.
    Working,
}

impl For {
    fn patience(self) -> Duration {
        Duration::from_secs(match self {
            Self::Looking => 30,
            Self::Working => 30 * 60,
        })
    }
}

/// What it wrote.
pub struct Answer {
    pub text: Vec<u8>,
    /// What it wrote for a person, also when it worked.
    pub remarks: String,
}

impl Program {
    /// It is found when it is first needed.
    pub fn new(search_path: Option<OsString>) -> Self {
        Self {
            search_path,
            is_missing: OnceLock::new(),
        }
    }

    /// Runs it in a repository. It can read the `input`. The error is all that it says, for the user.
    pub async fn run(
        &self,
        what_for: For,
        repository: &Path,
        arguments: &[&str],
        input: &[u8],
    ) -> Result<Answer, String> {
        let output = self.output(what_for, repository, arguments, input).await?;
        let remarks = String::from_utf8_lossy(&output.stderr).into_owned();
        if output.status.success() {
            return Ok(Answer {
                text: output.stdout,
                remarks,
            });
        }
        Err(for_the_user(
            &(remarks + &String::from_utf8_lossy(&output.stdout)),
        ))
    }

    /// Runs a command that looks, and answers with the number of conflicts beside the text. That is no error.
    pub async fn count(&self, repository: &Path, arguments: &[&str]) -> Result<String, String> {
        let output = self
            .output(For::Looking, repository, arguments, &[])
            .await?;
        match output.status.code() {
            Some(0..=127) => Ok(String::from_utf8_lossy(&output.stdout).into_owned()),
            _ => Err(for_the_user(&String::from_utf8_lossy(&output.stderr))),
        }
    }

    async fn output(
        &self,
        what_for: For,
        repository: &Path,
        arguments: &[&str],
        input: &[u8],
    ) -> Result<Output, String> {
        if self.is_missing.get().is_some() {
            return Err(MISSING.into());
        }
        // Otherwise this looks as if the program was missing.
        if !repository.is_dir() {
            return Err("The folder is gone.".into());
        }
        let git = self.command(what_for, repository, arguments).spawn();
        let git = git.map_err(|why| match why.kind() {
            ErrorKind::NotFound => self.missing(),
            _ => format!("Git does not start: {why}"),
        })?;
        let output = timeout(what_for.patience(), talk(git, input)).await;
        let output = output.map_err(|_| "Git takes too long, so it was stopped.")??;
        // This is what a Mac without the developer tools has instead of Git.
        let is_stub = !output.status.success()
            && String::from_utf8_lossy(&output.stderr).contains("xcode-select");
        if is_stub {
            return Err(self.missing());
        }
        Ok(output)
    }

    fn missing(&self) -> String {
        self.is_missing.get_or_init(|| ());
        MISSING.into()
    }

    fn command(&self, what_for: For, folder: &Path, arguments: &[&str]) -> Command {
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
        if what_for == For::Looking {
            // Git may save what it learned while looking. That would be a change to look at again, without an end.
            git.env("GIT_OPTIONAL_LOCKS", "0");
        }
        nobody_is_there(&mut git);
        // Its messages are looked at, too.
        git.env("LC_ALL", "C.UTF-8");
        git.stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        git.kill_on_drop(true);
        git
    }
}

/// Git and SSH ask in a terminal, where the user would never see it. Instead they fail and say why. Passwords that are saved,
/// and programs of the user that ask in a window, still work.
fn nobody_is_there(git: &mut Command) {
    git.env("GIT_TERMINAL_PROMPT", "0");
    git.env("GIT_EDITOR", "true");
    if std::env::var_os("SSH_ASKPASS").is_none() {
        git.env("SSH_ASKPASS", "false");
    }
    git.env("SSH_ASKPASS_REQUIRE", "force");
}

/// Both at once, because Git may write before it has read everything.
async fn talk(mut git: Child, input: &[u8]) -> Result<Output, String> {
    let mut to_git = git.stdin.take();
    let write = async {
        if let Some(to_git) = &mut to_git {
            // It does not have to read all of it.
            to_git.write_all(input).await.ok();
        }
        drop(to_git);
    };
    let ((), output) = tokio::join!(write, git.wait_with_output());
    output.map_err(|why| format!("Git broke: {why}"))
}

/// Without the advice for the command line.
fn for_the_user(said: &str) -> String {
    let lines = said.lines().filter(|line| !line.starts_with("hint:"));
    let lines = lines.map(|line| {
        let line = line.strip_prefix("fatal: ").unwrap_or(line);
        line.strip_prefix("error: ").unwrap_or(line)
    });
    let said = lines.collect::<Vec<_>>().join("\n");
    match said.trim() {
        "" => "Git failed, and does not say why.".into(),
        said => said.into(),
    }
}
