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

/// Writes the ignore files when there are none. Those that exist belong to the user.
///
/// The one for the folder can be missing on another branch, or be thrown away. Then Git would take the open chats for new files and
/// put them aside. So they have one of their own, which is always there.
pub fn keep_chats_out_of_git(project: &Path) -> io::Result<()> {
    let of_chats = project.join(".rusty/chats/.gitignore");
    if !of_chats.exists() {
        fs::write(of_chats, "*\n")?;
    }
    let file = project.join(".rusty/.gitignore");
    if file.exists() {
        return Ok(());
    }
    fs::write(file, IGNORED)
}
