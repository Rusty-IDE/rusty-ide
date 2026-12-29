//! Writes files safely.

use std::{
    fs::Permissions,
    io::{self, Write},
    path::Path,
};

use tempfile::NamedTempFile;

/// Replaces a whole file at once, so that neither a crash nor a program that reads it now finds half of it. Only the user can
/// read the new one.
pub fn replace_file(file: &Path, text: &str) -> io::Result<()> {
    replace(file, text, None)
}

/// The same, for a file of a project. It keeps these permissions.
pub fn replace_with(file: &Path, text: &str, permissions: Permissions) -> io::Result<()> {
    replace(file, text, Some(permissions))
}

fn replace(file: &Path, text: &str, permissions: Option<Permissions>) -> io::Result<()> {
    let folder = file.parent().unwrap_or(Path::new("/"));
    let mut new = NamedTempFile::new_in(folder)?;
    new.write_all(text.as_bytes())?;
    if let Some(permissions) = permissions {
        new.as_file().set_permissions(permissions)?;
    }
    new.as_file().sync_all()?;
    new.persist(file).map(drop).map_err(|why| why.error)
}
