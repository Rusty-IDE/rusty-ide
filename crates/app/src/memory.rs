//! What the app remembers by itself. Nobody chose it, so it is not among the settings.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::chats::Wait;

/// How many folders are offered again.
const MOST_FOLDERS: usize = 8;

/// See the module.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Memory {
    /// Folders that were opened, the last one first.
    pub folders: Vec<PathBuf>,
    /// Where the window was.
    pub window: Option<WindowPlace>,
    /// How much of the place for the tabs the right side has, when there are two. 1 is all of it.
    pub right_side: Option<f32>,
    /// The name of the provider whose usage the user looks at.
    pub usage_of: Option<String>,
    /// The chats that go on by themselves when a limit starts again.
    pub waits: Vec<Wait>,
}

/// Where a window is on the screen, in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct WindowPlace {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Memory {
    /// Puts a folder first in the list.
    pub fn opened(&mut self, folder: &Path) {
        self.folders.retain(|known| known != folder);
        self.folders.insert(0, folder.into());
        self.folders.truncate(MOST_FOLDERS);
    }
}
