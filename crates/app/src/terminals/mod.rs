//! Terminals, in which the user runs programs.
//!
//! # What it does
//! [`Terminals`] starts the user's shell. A [`Terminal`] takes what the user types, and tells what to show. The library
//! `alacritty_terminal` understands what programs print, and keeps the lines.
//!
//! # Where things are
//! `terminal.rs` is one terminal, and `screen.rs` what to draw of it. `keys.rs` and `mouse.rs` turn what the user does into what
//! programs expect. `find.rs` searches, and `links.rs` finds what can be opened.
//!
//! The agent does not use this. It runs its commands in the core.

mod find;
mod keys;
mod links;
mod mouse;
mod screen;
mod terminal;
#[cfg(test)]
mod tests;

use std::{collections::HashMap, path::Path, sync::Arc};

use alacritty_terminal::{
    event::WindowSize,
    grid::Dimensions,
    tty::{self, Options},
};

use crate::platform::Platform;

pub use alacritty_terminal::{index::Side, tty::Pty};

pub use self::{
    find::Where,
    keys::Key,
    links::Link,
    mouse::{Button, Mouse},
    screen::{Color, Cursor, Run, Screen, Shape, Style},
    terminal::{News, Select, Terminal},
};

/// Starts terminals. Cheap to share.
#[derive(Clone)]
pub struct Terminals {
    platform: Arc<dyn Platform>,
}

/// The shell that a terminal starts.
#[derive(Debug, Clone, Default)]
pub struct Shell {
    pub program: String,
    pub arguments: Vec<String>,
    /// What it needs beside the environment of the app.
    pub environment: HashMap<String, String>,
}

/// Whether a program runs in the shell now.
pub type IsBusy = Box<dyn Fn() -> bool + Send + Sync>;

/// How much a terminal can show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Size {
    pub columns: u16,
    pub lines: u16,
}

/// A place in what is shown of a terminal, counted from the top left.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cell {
    pub line: usize,
    pub column: usize,
}

impl Terminals {
    pub fn new(platform: Arc<dyn Platform>) -> Self {
        Self { platform }
    }

    /// Starts a shell in this folder. The error is for the user.
    pub fn open(&self, folder: &Path, size: Size) -> Result<Terminal, String> {
        let shell = self.platform.shell();
        let ours = [
            // What every program knows, and we understand.
            ("TERM", "xterm-256color"),
            ("COLORTERM", "truecolor"),
            ("TERM_PROGRAM", "Rusty"),
        ];
        let mut env = shell.environment;
        env.extend(ours.map(|(name, value)| (name.into(), value.into())));
        #[allow(clippy::needless_update, reason = "Windows has one more")]
        let options = Options {
            shell: Some(tty::Shell::new(shell.program.clone(), shell.arguments)),
            working_directory: Some(folder.into()),
            // The last thing it said may be why it ended.
            drain_on_exit: true,
            env,
            ..Options::default()
        };
        let failed = |why| format!("{} did not start: {why}", shell.program);
        let pty = tty::new(&options, size.into(), 0).map_err(failed)?;
        let is_busy = self.platform.is_busy(&pty);
        Terminal::new(pty, is_busy, folder, size).map_err(failed)
    }
}

impl From<Size> for WindowSize {
    fn from(size: Size) -> Self {
        Self {
            num_lines: size.lines,
            num_cols: size.columns,
            // Only programs that draw pictures want to know. We show none.
            cell_width: 0,
            cell_height: 0,
        }
    }
}

impl Dimensions for Size {
    fn total_lines(&self) -> usize {
        self.lines.into()
    }

    fn screen_lines(&self) -> usize {
        self.lines.into()
    }

    fn columns(&self) -> usize {
        self.columns.into()
    }
}
