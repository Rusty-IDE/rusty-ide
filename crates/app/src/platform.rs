//! What each system has to offer. The crate `rusty-platform` has the behaviours, and nothing outside of it asks which system
//! this is.

use std::{
    ffi::OsString,
    path::{Path, PathBuf},
    sync::Arc,
};

use crate::{
    notifications::Notifier,
    programs::Program,
    terminals::{IsBusy, Pty, Shell},
    updates::Installer,
};

/// The system the app runs on.
pub trait Platform: Send + Sync {
    /// The folder for the files of the app itself, such as the settings. It does not have to exist yet.
    fn data_folder(&self) -> Option<PathBuf>;

    /// The `PATH` that the user has in a terminal. `None` when the app has the same one anyway.
    ///
    /// It may ask the user's shell, so it can take seconds.
    fn search_path(&self) -> Option<OsString>;

    /// Where keys are kept safe.
    fn key_store(&self) -> Arc<dyn KeyStore>;

    /// Puts a file or folder into the trash, where the user can get it back.
    fn trash(&self, path: &Path) -> Result<(), String>;

    /// Shows notifications.
    fn notifier(&self) -> Arc<dyn Notifier>;

    /// Replaces the app with a new version.
    fn installer(&self) -> Arc<dyn Installer>;

    /// The shell for terminals.
    fn shell(&self) -> Shell;

    /// Tells later whether a program runs in the shell of this terminal.
    fn is_busy(&self, terminal: &Pty) -> IsBusy;

    /// The Codex program for this system.
    fn codex(&self) -> &'static Program;
}

/// Where keys are kept safe.
///
/// The user may be asked first, so everything here can take long.
pub trait KeyStore: Send + Sync {
    /// What the user knows it as, such as "the Keychain of this Mac".
    fn label(&self) -> &'static str;
    /// Whether it can be used at all. The error is for the user.
    fn check(&self) -> Result<(), String>;
    /// The key with this name, if there is one.
    fn read(&self, name: &str) -> Result<Option<String>, String>;
    /// Saves a key, in place of the old one.
    fn write(&self, name: &str, key: &str) -> Result<(), String>;
    /// Forgets a key. It is no problem when there is none.
    fn remove(&self, name: &str) -> Result<(), String>;
}
