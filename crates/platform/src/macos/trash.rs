//! The Trash of the Mac.

use std::path::Path;

use objc2_foundation::{NSFileManager, NSURL};

/// Without the Finder, which would ask the user for a permission first.
pub fn put(path: &Path) -> Result<(), String> {
    let path = NSURL::from_file_path(path).ok_or("The Trash cannot take this name.")?;
    let files = NSFileManager::defaultManager();
    let put = files.trashItemAtURL_resultingItemURL_error(&path, None);
    put.map_err(|why| why.localizedDescription().to_string())
}
