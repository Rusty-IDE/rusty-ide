//! Keeps what was found out about each repository on the disk, beside the settings. A repository gets nothing written into it.

use std::{
    fs,
    path::{Path, PathBuf},
};

use serde::{de::DeserializeOwned, Serialize};
use sha2::{Digest as _, Sha256};

use crate::files::replace_file;

/// A folder with one file for each repository.
#[derive(Clone)]
pub struct Kept(pub PathBuf);

impl Kept {
    /// `None` when there is none, or none that this version of Rusty can read. It is only made again then.
    pub fn read<T: DeserializeOwned>(&self, repository: &Path) -> Option<T> {
        let text = fs::read(self.file(repository)).ok()?;
        serde_json::from_slice(&text).ok()
    }

    pub fn write(&self, repository: &Path, what: &impl Serialize) -> Result<(), String> {
        let write = || {
            fs::create_dir_all(&self.0)?;
            replace_file(&self.file(repository), &serde_json::to_string(what)?)
        };
        write().map_err(|why| format!("The analysis could not be saved: {why}"))
    }

    /// With the name of the repository for people, and what tells it from others with the same name.
    fn file(&self, repository: &Path) -> PathBuf {
        let name = repository.file_name().unwrap_or_default().display();
        let path = format!(
            "{:x}",
            Sha256::digest(repository.as_os_str().as_encoded_bytes())
        );
        let path = path.get(..16).unwrap_or(&path);
        self.0.join(format!("{name}-{path}.json"))
    }
}
