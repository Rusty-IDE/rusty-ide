//! macOS.

mod codex;
mod installer;
mod keychain;
mod notifier;
mod trash;

use std::{
    ffi::OsString,
    path::{Path, PathBuf},
    sync::{Arc, OnceLock},
};

use rusty_app::{
    notifications::Notifier,
    platform::{KeyStore, Platform},
    programs::Program,
    terminals::{IsBusy, Pty, Shell},
    updates::Installer,
};

use crate::unix::{search_path, shell};

use self::{installer::ReplaceApp, keychain::Keychain, notifier::NotificationCenter};

/// See [`Platform`].
#[derive(Default)]
pub struct ThisComputer {
    /// The shell is asked only once.
    search_path: OnceLock<String>,
}

impl Platform for ThisComputer {
    /// `~/Library/Application Support/Rusty IDE`
    fn data_folder(&self) -> Option<PathBuf> {
        dirs::config_dir().map(|folder| folder.join("Rusty IDE"))
    }

    /// An app that was started from the Finder does not have the one of the terminal.
    fn search_path(&self) -> Option<OsString> {
        let path = self.search_path.get_or_init(search_path::of_the_user);
        Some(path.into())
    }

    fn key_store(&self) -> Arc<dyn KeyStore> {
        Arc::new(Keychain)
    }

    fn trash(&self, path: &Path) -> Result<(), String> {
        trash::put(path)
    }

    fn notifier(&self) -> Arc<dyn Notifier> {
        Arc::new(NotificationCenter)
    }

    fn installer(&self) -> Arc<dyn Installer> {
        Arc::new(ReplaceApp)
    }

    fn shell(&self) -> Shell {
        // A Mac has only this name for the letters that are not English.
        shell::of_the_user("/bin/zsh", "UTF-8")
    }

    fn is_busy(&self, terminal: &Pty) -> IsBusy {
        shell::is_busy(terminal)
    }

    fn codex(&self) -> &'static Program {
        &codex::CODEX
    }
}
