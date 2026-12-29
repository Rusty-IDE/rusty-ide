//! Lets the Codex program sign in.

use std::{path::Path, process::Stdio, time::Duration};

use tokio::{
    fs,
    io::{AsyncBufReadExt as _, AsyncRead, BufReader},
    process::Command,
    time::timeout,
};

use super::Step;

/// How long the user may take. The program itself would wait forever.
const PATIENCE: Duration = Duration::from_secs(15 * 60);

/// What the page to sign in begins with.
const PAGES: &str = "https://auth.openai.com/";

/// Runs `codex login`, which opens the browser by itself and waits there for the user. It keeps the sign-in in this folder, as
/// a file that Rusty can read. The program ends when this is dropped.
pub async fn run(
    program: &Path,
    folder: &Path,
    show: &(dyn Fn(Step) + Send + Sync),
) -> Result<(), String> {
    let not_started = |problem| format!("The Codex program did not start: {problem}");
    // It refuses to work without the folder.
    fs::create_dir_all(folder).await.map_err(not_started)?;
    let mut codex = Command::new(program)
        .args(["-c", "cli_auth_credentials_store=\"file\"", "login"])
        .env("CODEX_HOME", folder)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(not_started)?;
    let said = codex.stderr.take();
    let work = async {
        let last = match said {
            Some(said) => listen(said, show).await,
            None => String::new(),
        };
        let ended = codex.wait().await.map_err(not_started)?;
        let failed = || format!("The Codex program did not sign in: {last}");
        ended.success().then_some(()).ok_or_else(failed)
    };
    let done = timeout(PATIENCE, work).await;
    done.unwrap_or_else(|_| Err("The sign-in took too long. Start it again.".into()))
}

/// Shows the page once the program names it, and gives the last thing it said.
async fn listen(said: impl AsyncRead + Unpin, show: &(dyn Fn(Step) + Send + Sync)) -> String {
    let (mut lines, mut last) = (BufReader::new(said).lines(), String::new());
    while let Ok(Some(line)) = lines.next_line().await {
        let line = line.trim();
        if line.starts_with(PAGES) {
            show(Step {
                page: line.into(),
                code: None,
            });
        } else if !line.is_empty() {
            last = line.into();
        }
    }
    last
}
