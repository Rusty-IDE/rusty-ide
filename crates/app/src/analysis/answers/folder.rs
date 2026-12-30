//! What a folder is, or a whole repository.

use std::{
    cmp::Reverse,
    collections::{BTreeMap, BTreeSet, HashMap},
};

use crate::analysis::AnalysedFile;

use super::{
    text::{count, list, score, Card},
    view::View,
};

const MOST_FOLDERS: usize = 30;
const MOST_FILES: usize = 40;
const MOST_OTHERS: usize = 10;
const MOST_NAMED: usize = 5;

/// A file with this score is good enough not to be named.
const GOOD: f64 = 7.0;

pub fn say(view: &View<'_>, path: &str, files: &[&AnalysedFile]) -> String {
    let paths: BTreeSet<_> = files.iter().map(|file| &*file.path).collect();
    let (folders, loose) = inside(path, &paths);
    // Without folders, the list of files says it already.
    let most_used = (!folders.is_empty()).then(|| most_used(view, &paths));
    let folders = folders.into_iter();
    let folders = folders.map(|(folder, number)| format!("{folder}/ ({})", count(number, "file")));
    let users = paths.iter().flat_map(|path| view.graph.users(path));
    let used = paths.iter().flat_map(|path| view.graph.used(path));
    Card::new(heading(view, path, files))
        .line(
            "Packages",
            if path.is_empty() {
                packages(view)
            } else {
                String::new()
            },
        )
        .line("Folders", list(folders, MOST_FOLDERS))
        .line("Files", list(with_users(view, loose), MOST_FILES))
        .line("Uses", around(view, used.collect(), &paths))
        .line("Used by", around(view, users.collect(), &paths))
        .line(
            "Offers",
            list(
                view.offers(files.iter().map(|file| &*file.path)),
                MOST_NAMED,
            ),
        )
        .line("Most used", most_used.unwrap_or_default())
        .line("Changes most", most_changed(view, files))
        .line("Hardest to change", hardest(view, files, MOST_NAMED))
        .finish()
}

fn heading(view: &View<'_>, path: &str, files: &[&AnalysedFile]) -> String {
    let endings = files
        .iter()
        .filter_map(|file| Some(file.path.rsplit_once('.')?.1));
    let endings = most_first(endings).into_iter();
    let endings = endings.map(|(ending, number)| format!("{number} .{ending}"));
    let health = view.known.average(files);
    format!(
        "{}/ ({}: {}; {} of them tests){}",
        view.shown(path),
        count(files.len(), "file"),
        list(endings, MOST_OTHERS),
        files.iter().filter(|file| file.is_test).count(),
        health.map_or(String::new(), |health| format!(
            ", code health {}",
            score(health)
        ))
    )
}

/// The folders in it with how many files they have, and the files that are in none of them.
fn inside<'a>(path: &str, files: &BTreeSet<&'a str>) -> (Vec<(&'a str, usize)>, Vec<&'a str>) {
    let (mut folders, mut loose) = (Vec::new(), Vec::new());
    for &file in files {
        let rest = file.strip_prefix(path).unwrap_or(file);
        match rest.trim_start_matches('/').split_once('/') {
            Some((folder, _)) => folders.push(folder),
            None => loose.push(file),
        }
    }
    (most_first(folders), loose)
}

/// The packages, and how often they import each other.
fn packages(view: &View<'_>) -> String {
    let all = &view.known.snapshot;
    let names: HashMap<_, _> = all
        .graph
        .packages
        .iter()
        .map(|one| (&one.id, &*one.name))
        .collect();
    if names.len() < 2 {
        return String::new();
    }
    let uses = all.imports.edges.iter().filter_map(|edge| {
        let (from, to) = (edge.from_package.as_ref()?, edge.to_package.as_ref()?);
        let is_other = from != to;
        is_other.then_some((*names.get(from)?, *names.get(to)?))
    });
    let mut used: BTreeMap<_, BTreeSet<_>> = names
        .values()
        .map(|name| (*name, BTreeSet::new()))
        .collect();
    for (from, to) in uses {
        used.entry(from).or_default().insert(to);
    }
    let used = used.into_iter().map(|(name, used)| match used.len() {
        0 => name.to_owned(),
        _ => format!(
            "{name} (uses {})",
            list(used.into_iter().map(Into::into), MOST_NAMED)
        ),
    });
    list(used, MOST_FOLDERS)
}

/// The names of files with how many use them, most first.
fn with_users(view: &View<'_>, files: Vec<&str>) -> Vec<String> {
    let mut files: Vec<_> = files
        .into_iter()
        .map(|file| (file, view.graph.users(file).len()))
        .collect();
    files.sort_by_key(|(file, users)| (Reverse(*users), *file));
    let files = files.into_iter().map(|(file, users)| {
        let name = file.rsplit('/').next().unwrap_or(file);
        match users {
            0 => name.to_owned(),
            _ => format!("{name} (used by {users})"),
        }
    });
    files.collect()
}

/// The folders of these files, without the files `inside`.
fn around(view: &View<'_>, files: BTreeSet<&str>, inside: &BTreeSet<&str>) -> String {
    let folders = files.difference(inside);
    let folders = folders.map(|file| file.rsplit_once('/').map_or("", |(folder, _)| folder));
    let folders = most_first(folders).into_iter();
    let folders = folders
        .map(|(folder, number)| format!("{}/ ({})", view.shown(folder), count(number, "file")));
    list(folders, MOST_OTHERS)
}

fn most_used(view: &View<'_>, files: &BTreeSet<&str>) -> String {
    let mut files: Vec<_> = files
        .iter()
        .map(|file| (*file, view.graph.users(file).len()))
        .collect();
    files.retain(|(_, users)| *users > 0);
    files.sort_by_key(|(file, users)| (Reverse(*users), *file));
    let files = files.into_iter().take(MOST_NAMED);
    let files =
        files.map(|(file, users)| format!("{} (by {})", view.shown(file), count(users, "file")));
    list(files, MOST_NAMED)
}

fn most_changed(view: &View<'_>, files: &[&AnalysedFile]) -> String {
    let commits = |file: &AnalysedFile| file.changes.as_ref().map_or(0, |changes| changes.commits);
    let mut files: Vec<_> = files.iter().filter(|file| commits(file) > 1).collect();
    files.sort_by_key(|file| (Reverse(commits(file)), &file.path));
    let files = files.into_iter().take(MOST_NAMED);
    let files = files.map(|file| format!("{} ({} commits)", view.shown(&file.path), commits(file)));
    list(files, MOST_NAMED)
}

/// The files whose code needs work with their scores, worst first.
pub fn hardest(view: &View<'_>, files: &[&AnalysedFile], most: usize) -> String {
    let is_bad =
        |file: &&&AnalysedFile| !file.is_test && file.health().is_some_and(|score| score < GOOD);
    let mut bad: Vec<_> = files.iter().filter(is_bad).collect();
    bad.sort_by(|one, other| one.compare(other));
    let bad = bad.into_iter().take(most).filter_map(|file| {
        let score = file.health()?;
        Some(format!("{} ({score:.1} of 10)", view.shown(&file.path)))
    });
    list(bad, most)
}

/// How often each of them is there, most first.
fn most_first<'a>(all: impl IntoIterator<Item = &'a str>) -> Vec<(&'a str, usize)> {
    let mut counted = BTreeMap::new();
    for one in all {
        *counted.entry(one).or_default() += 1;
    }
    let mut counted: Vec<_> = counted.into_iter().collect();
    counted.sort_by_key(|(name, number)| (Reverse(*number), *name));
    counted
}
