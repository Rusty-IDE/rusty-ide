//! Programs of others that Rusty needs, such as the one that signs in to Codex.
//!
//! # What it does
//! Downloads a [`Program`] and finds it again. `unpack.rs` takes the one file out that is needed.
//!
//! # Why it is built this way
//! - Nothing is downloaded unless the user agreed. Whoever calls [`Programs::download`] has asked first.
//! - The version is fixed in the code, together with its checksum. So everyone gets the file that we tried, whatever the server
//!   sends.
//! - A program the user installed is not used, because we do not know its version.
//! - It appears in its place in one step. A download that was stopped or broke off leaves nothing there.
//!
//! # Known weaknesses
//! When the app itself is ended during a download, a part of it stays until the next one.

#[cfg(test)]
mod tests;
mod unpack;

use std::{fs, io, path::PathBuf};

use async_trait::async_trait;
use tempfile::TempDir;

use crate::{
    download::{self, not_saved, Download},
    processes::SignsOfLife,
    threads::blocking,
};

/// How the folder of a download begins.
const UNFINISHED: &str = "unfinished-";

/// A program in a fixed version, as it is for this system.
#[derive(Debug, PartialEq, Eq)]
pub struct Program {
    /// Its name for people, which is also that of its folder.
    pub name: &'static str,
    /// Who makes it.
    pub maker: &'static str,
    pub version: &'static str,
    /// Where it is: a `.tar.gz`.
    pub address: &'static str,
    /// The SHA-512 of what is there, in Base64.
    pub checksum: &'static str,
    /// How much is downloaded, in bytes.
    pub download_size: u64,
    /// How much stays on the disk, in bytes. May be rounded.
    pub size: u64,
    /// The program in the archive. Nothing else is taken out of it.
    pub file: &'static str,
}

impl Program {
    fn download(&self) -> Download {
        Download {
            address: self.address.into(),
            checksum: self.checksum.into(),
            size: self.download_size,
        }
    }
}

/// Has the programs that were downloaded.
#[async_trait]
pub trait Programs: Send + Sync {
    /// The file to run, if it is there.
    fn find(&self, program: &Program) -> Option<PathBuf>;

    /// Downloads it, in place of older versions. Only after the user agreed.
    async fn download(&self, program: &'static Program, signs: &SignsOfLife) -> Result<(), String>;
}

/// Keeps them in this folder, a folder for each program, and in it one for the version.
pub struct ProgramsOnDisk(pub PathBuf);

impl ProgramsOnDisk {
    fn place(&self, program: &Program) -> PathBuf {
        self.0.join(program.name).join(program.version)
    }
}

#[async_trait]
impl Programs for ProgramsOnDisk {
    fn find(&self, program: &Program) -> Option<PathBuf> {
        let file = self.place(program).join(program.name);
        file.is_file().then_some(file)
    }

    async fn download(&self, program: &'static Program, signs: &SignsOfLife) -> Result<(), String> {
        let all = self.0.join(program.name);
        // Is deleted when this is dropped, unless it became the program.
        let folder = blocking(move || begin(all).map_err(not_saved)).await?;
        let archive = folder.path().join("archive");
        download::to_file(&program.download(), &archive, signs).await?;
        signs.tell("Unpacking");
        let place = self.place(program);
        blocking(move || {
            unpack::one_file(&archive, program.file, &folder.path().join(program.name))?;
            fs::remove_file(&archive).map_err(not_saved)?;
            finish(&folder, &place).map_err(not_saved)
        })
        .await
    }
}

/// Makes an empty folder, and deletes what an earlier download left.
fn begin(all: PathBuf) -> io::Result<TempDir> {
    fs::create_dir_all(&all)?;
    delete_in(&all, |name| name.starts_with(UNFINISHED))?;
    tempfile::Builder::new().prefix(UNFINISHED).tempdir_in(all)
}

/// Puts the folder in its place, and deletes the other versions.
fn finish(folder: &TempDir, place: &PathBuf) -> io::Result<()> {
    if place.exists() {
        fs::remove_dir_all(place)?;
    }
    fs::rename(folder.path(), place)?;
    let (Some(all), Some(version)) = (place.parent(), place.file_name()) else {
        return Ok(());
    };
    delete_in(all, |name| {
        !name.starts_with(UNFINISHED) && *name != *version.to_string_lossy()
    })
}

fn delete_in(folder: &std::path::Path, which: impl Fn(&str) -> bool) -> io::Result<()> {
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() && which(&entry.file_name().to_string_lossy()) {
            fs::remove_dir_all(entry.path())?;
        }
    }
    Ok(())
}
