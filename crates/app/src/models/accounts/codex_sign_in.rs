//! Where Rusty keeps its sign-in to Codex.

use std::{
    fs,
    io::{self, ErrorKind},
    path::{Path, PathBuf},
};

use rusty_core::protocol::{CredentialError, CredentialName, Secret};

use crate::files::replace_file;

/// A folder of Rusty. The Codex program writes the sign-in into it, as `auth.json`.
///
/// It is not the folder that Codex uses by itself. So Rusty works the same for a user who never had Codex, and signing out of
/// one of the two leaves the other alone.
pub struct CodexSignIn(PathBuf);

impl CodexSignIn {
    /// The folder does not have to exist yet.
    pub fn new(folder: PathBuf) -> Self {
        Self(folder)
    }

    /// `name` is only for the error.
    pub fn read(&self, name: &CredentialName) -> Result<Secret, CredentialError> {
        match fs::read_to_string(self.file()) {
            Ok(text) => Ok(Secret::new(text)),
            Err(error) if error.kind() == ErrorKind::NotFound => {
                Err(CredentialError::Missing(name.clone()))
            }
            Err(error) => Err(unavailable(&error)),
        }
    }

    /// Saves a renewed one. `name` is only for the error.
    pub fn save(&self, name: &CredentialName, secret: &Secret) -> Result<(), CredentialError> {
        // When the user signed out in the meantime, it has to stay so.
        self.read(name)?;
        let saved = replace_file(&self.file(), secret.reveal());
        saved.map_err(|error| unavailable(&error))
    }

    pub fn folder(&self) -> &Path {
        &self.0
    }

    pub fn remove(&self) -> Result<(), CredentialError> {
        match fs::remove_file(self.file()) {
            Err(error) if error.kind() != ErrorKind::NotFound => Err(unavailable(&error)),
            _ => Ok(()),
        }
    }

    fn file(&self) -> PathBuf {
        self.0.join("auth.json")
    }
}

fn unavailable(error: &io::Error) -> CredentialError {
    CredentialError::Unavailable(format!("the sign-in of Codex: {error}"))
}
