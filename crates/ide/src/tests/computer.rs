//! The computer on which the made-up app runs. Only its files are real.

use std::{
    ffi::OsString,
    path::{Path, PathBuf},
    sync::Arc,
};

use async_trait::async_trait;
use rusty_app::{
    files::{Files, FilesOnDisk},
    notifications::{Clicked, Notification, Notifier},
    platform::{KeyStore, Platform},
    programs::Program,
    terminals::{IsBusy, Pty, Shell, Terminals},
    updates::Installer,
    Threads,
};

use super::made_up_provider::PROGRAM;

/// A computer without a trash.
struct Computer;

impl Platform for Computer {
    fn data_folder(&self) -> Option<PathBuf> {
        None
    }

    fn search_path(&self) -> Option<OsString> {
        None
    }

    fn key_store(&self) -> Arc<dyn KeyStore> {
        unreachable!("the made-up provider has no keys")
    }

    fn trash(&self, path: &Path) -> Result<(), String> {
        std::fs::remove_file(path).map_err(|why| why.to_string())
    }

    fn notifier(&self) -> Arc<dyn Notifier> {
        Arc::new(NoNotifications)
    }

    fn installer(&self) -> Arc<dyn Installer> {
        Arc::new(NoInstaller)
    }

    fn shell(&self) -> Shell {
        Shell {
            program: "/bin/sh".into(),
            ..Shell::default()
        }
    }

    /// As if something always runs.
    fn is_busy(&self, _: &Pty) -> IsBusy {
        Box::new(|| true)
    }

    fn codex(&self) -> &'static Program {
        &PROGRAM
    }
}

/// Says so, like a system that does not allow them.
pub struct NoNotifications;

#[async_trait]
impl Notifier for NoNotifications {
    async fn show(&self, _: Notification) -> Result<Clicked, String> {
        Err("they are not allowed".into())
    }

    async fn put_away(&self, _: &str) {}
}

/// Says that it does not work, so that no test starts the app again.
pub struct NoInstaller;

impl Installer for NoInstaller {
    fn system(&self) -> &'static str {
        "made-up"
    }

    fn install(&self, _: &Path) -> Result<(), String> {
        Err("it cannot be replaced".into())
    }
}

pub fn terminals() -> Terminals {
    Terminals::new(Arc::new(Computer))
}

pub fn files(threads: &Threads) -> Arc<dyn Files> {
    Arc::new(FilesOnDisk {
        threads: threads.clone(),
        platform: Arc::new(Computer),
    })
}

/// Two repositories and a file.
pub fn folder() -> tempfile::TempDir {
    let folder = tempfile::tempdir().unwrap();
    for repository in ["one", "two"] {
        let git = folder.path().join(repository).join(".git");
        std::fs::create_dir_all(&git).unwrap();
        std::fs::write(git.join("HEAD"), "ref: refs/heads/main").unwrap();
    }
    std::fs::write(folder.path().join("a.rs"), "fn main() {}").unwrap();
    folder
}
