//! The sign-in of the Codex program.

use std::{
    env, fs,
    io::{self, ErrorKind},
    path::{Path, PathBuf},
};

use rusty_core::protocol::{CredentialError, CredentialName, Secret};

use crate::files::replace_file;

/// The folder of the Codex program. It keeps its sign-in there, in `auth.json`, and we use the same file. So nobody has to
/// sign in twice, and a sign-in that one of the two renews works for the other as well.
///
/// Known weakness: Codex can also be set to keep it in the Keychain. That is not supported, and the user is told.
pub struct CodexSignIn(PathBuf);

impl Default for CodexSignIn {
    fn default() -> Self {
        let usual = || dirs::home_dir().unwrap_or_default().join(".codex");
        Self(env::var_os("CODEX_HOME").map_or_else(usual, PathBuf::from))
    }
}

impl CodexSignIn {
    #[cfg(test)]
    pub fn at(folder: &Path) -> Self {
        Self(folder.into())
    }

    /// `name` is only for the error.
    pub fn read(&self, name: &CredentialName) -> Result<Secret, CredentialError> {
        match fs::read_to_string(self.file()) {
            Ok(text) => Ok(Secret::new(text)),
            Err(error) if error.kind() != ErrorKind::NotFound => Err(unavailable(&error)),
            Err(_) if self.is_in_keychain() => Err(CredentialError::Unavailable(
                "Codex keeps its sign-in in the Keychain, which Rusty cannot read. Set \
                 cli_auth_credentials_store to \"file\" in Codex's config.toml and sign in again"
                    .into(),
            )),
            Err(_) => Err(CredentialError::Missing(name.clone())),
        }
    }

    pub fn save(&self, secret: &Secret) -> Result<(), CredentialError> {
        // The file can be a link to another place, which has to stay one.
        let file = fs::canonicalize(self.file());
        let saved = file.and_then(|file| replace_file(&file, secret.reveal()));
        saved.map_err(|error| unavailable(&error))
    }

    pub fn folder(&self) -> &Path {
        &self.0
    }

    /// Also signs out the Codex program.
    pub fn remove(&self) -> Result<(), CredentialError> {
        match fs::remove_file(self.file()) {
            Err(error) if error.kind() != ErrorKind::NotFound => Err(unavailable(&error)),
            _ => Ok(()),
        }
    }

    fn file(&self) -> PathBuf {
        self.0.join("auth.json")
    }

    /// With "auto", Codex takes the Keychain when there is one.
    fn is_in_keychain(&self) -> bool {
        let settings = fs::read_to_string(self.0.join("config.toml")).unwrap_or_default();
        let mut lines = settings.lines().map(str::trim);
        lines.any(|line| {
            line.starts_with("cli_auth_credentials_store")
                && (line.contains("keyring") || line.contains("auto\""))
        })
    }
}

fn unavailable(error: &io::Error) -> CredentialError {
    CredentialError::Unavailable(format!("the sign-in of Codex: {error}"))
}
