//! Where the specs are.

use std::{
    fs,
    path::{Component, Path, PathBuf},
};

/// It can name another folder, such as `{"root": "docs/specs"}`.
const SAYS_WHERE: &str = ".rusty/specs.json";
const USUAL: &str = "specs";
/// For a folder that only holds repositories. It has no files of its own, so these stay out of sight.
const AROUND_REPOSITORIES: &str = ".rusty/specs";

/// Where the specs of this folder are, or where they would be.
pub fn specs_of(folder: &Path) -> PathBuf {
    if let Some(chosen) = chosen(folder) {
        return folder.join(chosen);
    }
    let [usual, around] = [USUAL, AROUND_REPOSITORIES].map(|place| folder.join(place));
    let is_repository = folder.join(".git").exists();
    if is_specs(&usual) || (is_repository && !is_specs(&around)) {
        usual
    } else {
        around
    }
}

/// Whether these are specs. Other projects have a folder with this name for something else.
pub fn is_specs(folder: &Path) -> bool {
    let ours = ["project.md", "changes", "capabilities"];
    ours.iter().any(|name| folder.join(name).exists())
}

/// A folder outside does not count.
fn chosen(folder: &Path) -> Option<PathBuf> {
    let text = fs::read_to_string(folder.join(SAYS_WHERE)).ok()?;
    let says: serde_json::Value = serde_json::from_str(&text).ok()?;
    let chosen = PathBuf::from(says.get("root")?.as_str()?);
    let mut parts = chosen.components();
    let is_inside = parts.all(|part| matches!(part, Component::Normal(_)));
    (is_inside && !chosen.as_os_str().is_empty()).then_some(chosen)
}
