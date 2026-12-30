//! A computer that only exists here.

use std::{
    collections::HashMap,
    ffi::OsString,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

use crate::{
    notifications::Notifier,
    platform::{KeyStore, Platform},
    programs::Program,
    terminals::{IsBusy, Pty, Shell},
};

use super::{codex_program::CODEX, notifications::Board};

/// Keeps keys only in memory, so that no test touches the real ones.
#[derive(Clone, Default)]
pub struct Drawer(pub Arc<Mutex<HashMap<String, String>>>);

impl KeyStore for Drawer {
    fn label(&self) -> &'static str {
        "a drawer"
    }

    fn check(&self) -> Result<(), String> {
        Ok(())
    }

    fn read(&self, name: &str) -> Result<Option<String>, String> {
        Ok(self.0.lock().unwrap().get(name).cloned())
    }

    fn write(&self, name: &str, key: &str) -> Result<(), String> {
        self.0.lock().unwrap().insert(name.into(), key.into());
        Ok(())
    }

    fn remove(&self, name: &str) -> Result<(), String> {
        self.0.lock().unwrap().remove(name);
        Ok(())
    }
}

impl Platform for Drawer {
    fn trash(&self, path: &Path) -> Result<(), String> {
        std::fs::remove_file(path).map_err(|why| why.to_string())
    }

    fn notifier(&self) -> Arc<dyn Notifier> {
        Arc::new(Board::default())
    }

    fn shell(&self) -> Shell {
        Shell {
            program: "/bin/sh".into(),
            ..Shell::default()
        }
    }

    fn is_busy(&self, _: &Pty) -> IsBusy {
        Box::new(|| false)
    }

    fn codex(&self) -> &'static Program {
        &CODEX
    }

    fn data_folder(&self) -> Option<PathBuf> {
        None
    }

    fn search_path(&self) -> Option<OsString> {
        None
    }

    fn key_store(&self) -> Arc<dyn KeyStore> {
        Arc::new(self.clone())
    }
}
