//! Takes a program out of its archive.

use std::{fs::File, io, path::Path};

use flate2::read::GzDecoder;
use tar::{Archive, Entry};

use crate::download::not_saved;

/// Saves one file of the archive here, ready to run. The rest stays inside.
pub fn one_file(archive: &Path, wanted: &str, target: &Path) -> Result<(), String> {
    let archive = File::open(archive).map_err(not_saved)?;
    let mut archive = Archive::new(GzDecoder::new(archive));
    for entry in archive.entries().map_err(damaged)? {
        let mut entry = entry.map_err(damaged)?;
        if is(&entry, wanted).map_err(damaged)? {
            // It keeps the permission to run.
            return entry.unpack(target).map(drop).map_err(not_saved);
        }
    }
    Err("the program is not in what was downloaded".into())
}

/// Links do not count.
fn is(entry: &Entry<'_, impl io::Read>, wanted: &str) -> io::Result<bool> {
    let is_wanted = entry.path()? == Path::new(wanted);
    Ok(is_wanted && entry.header().entry_type().is_file())
}

#[expect(clippy::needless_pass_by_value, reason = "it is given to map_err")]
fn damaged(problem: io::Error) -> String {
    format!("what was downloaded cannot be unpacked: {problem}")
}
