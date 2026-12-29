//! What the app remembers: the folders opened last, and the model.
//!
//! One small JSON file in the user's folder for settings. Keys never go in here.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

/// How many folders are offered again.
const MOST_FOLDERS: usize = 8;

/// See the module.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Folders that were opened, the last one first.
    pub folders: Vec<PathBuf>,
    /// The model that answers. `None` until the user picks one.
    pub model: Option<ChosenModel>,
}

/// A model the user picked.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChosenModel {
    /// The name of its provider.
    pub provider: String,
    /// Its name with the provider.
    pub name: String,
    /// Its name for people.
    pub label: String,
}

impl Settings {
    /// Reads them. A file that is missing or broken counts as empty: the user picks again, and that is all.
    pub fn load() -> Self {
        file().map(|file| Self::read(&file)).unwrap_or_default()
    }

    /// Saves them.
    pub fn save(&self) -> io::Result<()> {
        let file = file().ok_or_else(|| io::Error::other("there is no folder for settings"))?;
        self.write(&file)
    }

    /// Puts a folder first in the list.
    pub fn opened(&mut self, folder: &Path) {
        self.folders.retain(|known| known != folder);
        self.folders.insert(0, folder.into());
        self.folders.truncate(MOST_FOLDERS);
    }

    fn read(file: &Path) -> Self {
        let text = fs::read_to_string(file).unwrap_or_default();
        serde_json::from_str(&text).unwrap_or_default()
    }

    fn write(&self, file: &Path) -> io::Result<()> {
        if let Some(folder) = file.parent() {
            fs::create_dir_all(folder)?;
        }
        fs::write(file, serde_json::to_string_pretty(self)?)
    }
}

fn file() -> Option<PathBuf> {
    dirs::config_dir().map(|folder| folder.join("Rusty IDE/settings.json"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_come_back_as_they_were_saved() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("new/settings.json");
        let mut settings = Settings::default();
        settings.opened(Path::new("/a"));
        settings.model = Some(ChosenModel {
            provider: "codex".into(),
            name: "m".into(),
            label: "M".into(),
        });
        settings.write(&file).unwrap();
        assert_eq!(Settings::read(&file), settings);
    }

    #[test]
    fn a_broken_file_counts_as_empty() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("settings.json");
        fs::write(&file, "{ not json").unwrap();
        assert_eq!(Settings::read(&file), Settings::default());
    }

    #[test]
    fn a_folder_is_listed_once_and_the_list_stays_short() {
        let mut settings = Settings::default();
        for number in 0..20 {
            settings.opened(Path::new(&format!("/{number}")));
        }
        settings.opened(Path::new("/15"));
        assert_eq!(settings.folders.len(), MOST_FOLDERS);
        assert_eq!(settings.folders[..2], ["/15", "/19"].map(PathBuf::from));
    }
}
