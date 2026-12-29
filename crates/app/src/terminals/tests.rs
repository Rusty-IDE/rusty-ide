//! With a real shell.

use std::{fs, path::Path, sync::Arc, time::Duration};

use alacritty_terminal::index::Side;
use tempfile::{tempdir, TempDir};
use tokio::time::timeout;

use crate::tests::Drawer;

use super::*;

const SIZE: Size = Size {
    columns: 40,
    lines: 6,
};

fn start() -> (Terminal, TempDir) {
    let folder = tempdir().unwrap();
    let terminals = Terminals::new(Arc::new(Drawer::default()));
    (terminals.open(folder.path(), SIZE).unwrap(), folder)
}

impl Screen {
    fn text(&self) -> String {
        let mut text = String::new();
        for line in &self.lines {
            let mut end = 0;
            for run in line {
                text += &" ".repeat(run.column - end);
                text += &run.text;
                end = run.column + run.width;
            }
            text.push('\n');
        }
        text
    }
}

/// Waits until the screen is so.
async fn until(terminal: &Terminal, is_so: impl Fn(&Screen) -> bool) -> Screen {
    let mut news = terminal.news();
    let found = async {
        loop {
            let screen = terminal.screen();
            if is_so(&screen) {
                return screen;
            }
            news.changed().await.unwrap();
        }
    };
    let found = timeout(Duration::from_secs(10), found).await;
    found.unwrap_or_else(|_| panic!("{}", terminal.screen().text()))
}

async fn shows(terminal: &Terminal, text: &str) -> Screen {
    until(terminal, |screen| screen.text().contains(text)).await
}

#[tokio::test]
async fn a_command_runs_in_the_folder_and_its_colours_are_shown() {
    let (terminal, folder) = start();
    fs::write(folder.path().join("here.txt"), "").unwrap();
    terminal.write("ls; printf '\\033[1;31mred\\033[0m %s\\n' $TERM $((40+2))\r");
    let screen = shows(&terminal, "42").await;
    assert!(screen.text().contains("here.txt"));
    let runs: Vec<_> = screen.lines.iter().flatten().collect();
    let red = runs.iter().find(|run| run.text == "red").unwrap();
    assert_eq!(red.style.color, Color::Basic(1));
    assert!(red.style.is_bold);
}

#[tokio::test]
async fn it_grows_and_ends_with_the_shell() {
    let (terminal, _folder) = start();
    terminal.resize(Size {
        columns: 77,
        lines: 9,
    });
    terminal.write("stty size\r");
    let screen = shows(&terminal, "9 77").await;
    assert_eq!(screen.lines.len(), 9);
    terminal.write("exit 3\r");
    let mut news = terminal.news();
    let ended = news.wait_for(|news| news.ended == Some(false));
    drop(
        timeout(Duration::from_secs(10), ended)
            .await
            .unwrap()
            .unwrap(),
    );
    // Nobody listens any more, and that is no problem.
    terminal.write("x");
}

#[tokio::test]
async fn old_lines_can_be_seen_searched_and_copied() {
    let (terminal, _folder) = start();
    terminal.write("for i in 1 2 3 4 5 6 7 8 9; do echo Line-$i.; done; echo end\r");
    shows(&terminal, "\nend").await;
    assert!(!terminal.screen().text().contains("Line-1."));
    assert!(terminal.find("line-1.", Where::FromEnd));
    assert!(terminal.screen().text().contains("Line-1."));
    assert_eq!(terminal.selected().as_deref(), Some("Line-1."));
    assert!(!terminal.find("line-1x", Where::FromEnd));
    assert!(terminal.find("line-", Where::FromEnd));
    assert!(terminal.find("line-", Where::Above));
    assert!(terminal.screen().text().contains("Line-8."));

    terminal.scroll(-100);
    let screen = terminal.screen();
    let at = |line: &Vec<Run>| line.iter().any(|run| run.text.starts_with("Line-9"));
    let line = screen.lines.iter().position(at).unwrap();
    terminal.select(Cell { line, column: 2 }, Side::Left, Select::Words);
    assert_eq!(terminal.selected().as_deref(), Some("Line-9."));
    terminal.select(Cell { line, column: 0 }, Side::Left, Select::Letters);
    terminal.select_to(Cell { line, column: 3 }, Side::Right);
    assert_eq!(terminal.selected().as_deref(), Some("Line"));
    terminal.clear();
    until(&terminal, |screen| screen.history == 0).await;
}

#[tokio::test]
async fn pasted_lines_do_not_run_when_the_program_can_tell() {
    let (terminal, _folder) = start();
    terminal.write("printf '\\033[?2004h'; cat -v\r");
    until(&terminal, |_| {
        let term = terminal.term.lock();
        term.mode()
            .contains(alacritty_terminal::term::TermMode::BRACKETED_PASTE)
    })
    .await;
    terminal.paste("one\x1b[201~\r");
    terminal.write("\r");
    shows(&terminal, "^[[200~one[201~").await;
}

#[tokio::test]
async fn places_in_files_and_addresses_can_be_opened() {
    let (terminal, folder) = start();
    let file = folder.path().join("a.rs");
    fs::write(&file, "").unwrap();
    terminal.write("clear; echo '(a.rs:12:5) https://made.up/x. no.rs file:///etc'; echo end\r");
    let screen = until(&terminal, |screen| {
        screen.text().starts_with("(a.rs:12:5)") && screen.text().contains("\nend")
    })
    .await;
    let line = screen
        .lines
        .iter()
        .position(|line| line.iter().any(|run| run.text.contains("a.rs")));
    let line = line.unwrap();
    let link = |column| terminal.link(Cell { line, column });
    let place = Link::File {
        path: file,
        line: Some(12),
    };
    assert_eq!(link(3), Some(place));
    assert_eq!(link(20), Some(Link::Web("https://made.up/x".into())));
    assert_eq!(link(32), None, "there is no such file");
    assert_eq!(link(37), None, "only a browser opens links");
}

#[tokio::test]
async fn closing_ends_the_shell_and_what_runs_in_it() {
    let (terminal, folder) = start();
    let pid = folder.path().join("pid");
    terminal.write("sh -c 'echo $$ > pid; exec sleep 1000'\r");
    let pid = wait_for(&pid).await;
    drop(terminal);
    let runs = || {
        let ps = std::process::Command::new("ps").args(["-p", &pid]).output();
        ps.unwrap().status.success()
    };
    let ended = async {
        while runs() {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    timeout(Duration::from_secs(10), ended).await.unwrap();
}

async fn wait_for(file: &Path) -> String {
    let written = async {
        loop {
            let text = fs::read_to_string(file).unwrap_or_default();
            if text.ends_with('\n') {
                return text.trim().into();
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    timeout(Duration::from_secs(10), written).await.unwrap()
}
