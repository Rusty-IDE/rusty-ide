//! The sign-in of the Codex program.

use std::{
    env, fs,
    io::{self, ErrorKind, Write},
    path::{Path, PathBuf},
};

use rusty_core::protocol::{CredentialError, CredentialName, Secret};
use tempfile::NamedTempFile;

/// The folder of the Codex program. It keeps its sign-in there, in `auth.json`, and we use the same file. So nobody has to
/// sign in twice, and a sign-in that one of the two renews works for the other as well.
///
/// Known weakness: Codex can also be set to keep it in the Keychain. That is not supported, and the user is told.
pub struct CodexSignIn(PathBuf);

impl Default for CodexSignIn {
    fn default() -> Self {
        let usual = || PathBuf::from(env::var_os("HOME").unwrap_or_default()).join(".codex");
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
        replace_file(&self.file(), secret).map_err(|error| unavailable(&error))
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

/// Replaces the whole file at once, so that neither a crash nor a program that reads it now finds half of it. Only the user
/// can read the new one.
fn replace_file(file: &Path, text: &Secret) -> io::Result<()> {
    // The file can be a link to another place, which has to stay one.
    let file = fs::canonicalize(file)?;
    let mut new = NamedTempFile::new_in(file.parent().unwrap_or(Path::new("/")))?;
    new.write_all(text.reveal().as_bytes())?;
    new.as_file().sync_all()?;
    new.persist(file).map(drop).map_err(|problem| problem.error)
}
