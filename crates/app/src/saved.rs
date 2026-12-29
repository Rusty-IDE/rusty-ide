//! Something that is kept for the next time the app starts.
//!
//! # Why it is built this way
//! There is one way to change it, which saves it and tells everyone who shows it. So nothing on the screen can be different
//! from what is saved.
//!
//! # Known weaknesses
//! - Two windows of two running apps do not see each other's changes, and the last one to save wins.

use std::{
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
    sync::{Mutex, PoisonError},
};

use serde::{de::DeserializeOwned, Serialize};
use tokio::sync::watch;

use crate::files::replace_file;

/// Changes one thing or several.
pub type Edit<'a, T> = Box<dyn FnOnce(&mut T) + 'a>;

/// Keeps a value.
pub trait Saved<T>: Send + Sync {
    /// What it is now.
    fn now(&self) -> T;

    /// Changes it and saves it. When it cannot be saved, the change still counts until the app quits.
    fn change(&self, edit: Edit<'_, T>) -> Result<(), String>;

    /// Tells when it is different.
    fn changes(&self) -> watch::Receiver<T>;
}

/// Keeps a value in a JSON file that people can read.
pub struct JsonFile<T> {
    file: PathBuf,
    now: watch::Sender<T>,
    /// One change after the other.
    changing: Mutex<()>,
}

impl<T: Default + DeserializeOwned> JsonFile<T> {
    /// Reads the file. A missing one means that nothing was changed yet. One that cannot be understood is set aside, so that
    /// nothing in it is lost, and the text is for the user.
    pub fn open(file: PathBuf) -> (Self, Option<String>) {
        let (value, problem) = match read(&file) {
            Ok(value) => (value, None),
            Err(why) => (T::default(), Some(set_aside(&file, &why))),
        };
        let now = watch::Sender::new(value);
        let changing = Mutex::default();
        let opened = Self {
            file,
            now,
            changing,
        };
        (opened, problem)
    }
}

impl<T: Clone + PartialEq + Serialize + Send + Sync> Saved<T> for JsonFile<T> {
    fn now(&self) -> T {
        self.now.borrow().clone()
    }

    fn change(&self, edit: Edit<'_, T>) -> Result<(), String> {
        let _one_at_a_time = self.changing.lock().unwrap_or_else(PoisonError::into_inner);
        let mut new = self.now();
        edit(&mut new);
        if new == self.now() {
            return Ok(());
        }
        let written = write(&self.file, &new);
        self.now.send_replace(new);
        written.map_err(|why| format!("{} could not be saved: {why}", self.file.display()))
    }

    fn changes(&self) -> watch::Receiver<T> {
        self.now.subscribe()
    }
}

fn read<T: Default + DeserializeOwned>(file: &Path) -> Result<T, String> {
    match fs::read_to_string(file) {
        Ok(text) => serde_json::from_str(&text).map_err(|why| why.to_string()),
        Err(why) if why.kind() == ErrorKind::NotFound => Ok(T::default()),
        Err(why) => Err(why.to_string()),
    }
}

fn write<T: Serialize>(file: &Path, value: &T) -> std::io::Result<()> {
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    replace_file(file, &serde_json::to_string_pretty(value)?)
}

fn set_aside(file: &Path, why: &str) -> String {
    let name = file.file_name().unwrap_or_default().display();
    let aside = file.with_extension("damaged.json");
    match fs::rename(file, &aside) {
        Ok(()) => format!(
            "{name} is damaged, so Rusty starts with a new one. The old one is {}. ({why})",
            aside.display()
        ),
        Err(problem) => format!(
            "{name} is damaged ({why}) and could not be set aside ({problem}). The next change replaces it."
        ),
    }
}
