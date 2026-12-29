//! The folder `.rusty` of a project.

use std::{fs, io, path::Path};

/// Git keeps what a team shares. Chats and everything new stay on this computer.
const IGNORED: &str = "\
# Git keeps only what a team shares. Everything else stays on this computer.
/*
!/.gitignore
!/skills/
!/ways-of-working.md
!/workflows/
!/guidelines/
!/specs/
";

/// Writes the ignore file of the folder when there is none. One that exists belongs to the user.
pub fn keep_chats_out_of_git(project: &Path) -> io::Result<()> {
    let file = project.join(".rusty/.gitignore");
    if file.exists() {
        return Ok(());
    }
    fs::write(file, IGNORED)
}
