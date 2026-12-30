//! Lays the files out as a map: each one is as large as its code, and lies in the frame of its folder.

use std::collections::BTreeMap;

use crate::analysis::AnalysedFile;

use super::squares::{squares, Place};

/// The space for the name of a folder.
const NAME: f64 = 18.;

/// The space around what a folder holds.
const EDGE: f64 = 2.;

/// A folder that is smaller has no space for its name.
const SMALLEST_NAMED: (f64, f64) = (48., 40.);

/// What is smaller cannot be seen, or clicked.
const SMALLEST: f64 = 3.;

/// Something on the map. Those in a folder come after it.
pub struct Tile<'a> {
    pub place: Place,
    pub what: What<'a>,
}

pub enum What<'a> {
    Folder {
        path: String,
        /// `None` when the frame has no space for it.
        name: Option<String>,
    },
    File(&'a AnalysedFile),
}

/// The map of the files in a folder. An empty one is the whole repository.
pub fn map<'a>(files: &[&'a AnalysedFile], folder: &str, width: f64, height: f64) -> Vec<Tile<'a>> {
    let mut tiles = Vec::new();
    let prefix = match folder {
        "" => String::new(),
        folder => format!("{folder}/"),
    };
    let files = files.iter().copied();
    let inside = files.filter(|file| file.lines() > 0 && file.path.starts_with(&prefix));
    let all = Place {
        x: 0.,
        y: 0.,
        width,
        height,
    };
    lay_out(&inside.collect::<Vec<_>>(), &prefix, all, &mut tiles);
    tiles
}

/// `prefix` is the start of all their paths.
fn lay_out<'a>(files: &[&'a AnalysedFile], prefix: &str, room: Place, tiles: &mut Vec<Tile<'a>>) {
    let mut children = BTreeMap::<&str, Vec<&AnalysedFile>>::new();
    for &file in files {
        let rest = &file.path[prefix.len()..];
        let name = rest.split_inclusive('/').next().unwrap_or(rest);
        children.entry(name).or_default().push(file);
    }
    let sized = children.into_iter().map(|child| {
        let lines: f64 = child.1.iter().map(|file| f64::from(file.lines())).sum();
        (child, lines)
    });
    for ((name, files), place) in squares(sized.collect(), room) {
        if place.width < SMALLEST || place.height < SMALLEST {
            continue;
        }
        if name.ends_with('/') {
            add_folder(&files, prefix, name, place, tiles);
        } else {
            let files = files.into_iter().map(What::File);
            tiles.extend(files.map(|what| Tile { place, what }));
        }
    }
}

fn add_folder<'a>(
    files: &[&'a AnalysedFile],
    prefix: &str,
    name: &str,
    place: Place,
    tiles: &mut Vec<Tile<'a>>,
) {
    let mut inside = format!("{prefix}{name}");
    // A folder that holds only another one, as in `src/main/java`, needs no frame of its own.
    while let Some(next) = only_folder(files, &inside) {
        inside += next;
    }
    let is_named = place.width >= SMALLEST_NAMED.0 && place.height >= SMALLEST_NAMED.1;
    let name = inside[prefix.len()..].trim_end_matches('/').to_owned();
    tiles.push(Tile {
        place,
        what: What::Folder {
            path: inside.trim_end_matches('/').into(),
            name: is_named.then_some(name),
        },
    });
    let top = if is_named { NAME } else { EDGE };
    let room = Place {
        x: place.x + EDGE,
        y: place.y + top,
        width: place.width - 2. * EDGE,
        height: place.height - top - EDGE,
    };
    lay_out(files, &inside, room, tiles);
}

/// The folder in which all of them are, with the `/` at its end.
fn only_folder<'a>(files: &[&'a AnalysedFile], prefix: &str) -> Option<&'a str> {
    let rest = files.first()?.path.get(prefix.len()..)?;
    let name = &rest[..=rest.find('/')?];
    let is_in = |file: &&AnalysedFile| file.path[prefix.len()..].starts_with(name);
    files.iter().all(is_in).then_some(name)
}
