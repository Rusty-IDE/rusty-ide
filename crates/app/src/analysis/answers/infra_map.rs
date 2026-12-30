//! How does the infrastructure hang together?

use std::{
    cmp::Reverse,
    collections::{BTreeMap, BTreeSet},
};

use rusty_infra_analysis::{InfraGraph, TerraformModule};

use crate::analysis::AnalysedFile;

use super::{
    infra_parts::{module, unit},
    text::{count, list, Card},
    view::View,
};

const MOST_PLACES: usize = 40;
const MOST_NAMED: usize = 6;
const MOST_FILES: usize = 12;
const MOST_ISSUES: usize = 15;

/// Up to so many modules and units are shown with everything in them.
const MOST_IN_FULL: usize = 6;

const NOT_IN_THIS: &str = "what really runs, and uses from other repositories";

/// Without paths, or with many places in them, each module gets one line.
pub fn say(view: &View<'_>, paths: &[String]) -> String {
    let answers = paths.iter().map(|path| {
        let files = view.files(path).into_iter();
        let files: Vec<_> = files.filter(|file| file.runs_on.is_some()).collect();
        let Some(first) = files.first() else {
            return format!("{}/ has no files of infrastructure.", view.shown(path));
        };
        // A file means the module it is in.
        let is_file = view.file(path).is_some();
        let folder = if is_file {
            folder_of(&first.path)
        } else {
            path
        };
        in_folder(view, folder, &files)
    });
    answers.collect::<Vec<_>>().join("\n\n")
}

fn in_folder(view: &View<'_>, folder: &str, files: &[&AnalysedFile]) -> String {
    let all = connections(view);
    let is_inside = |place: &&String| is_in(place, folder);
    let modules: Vec<_> = all.modules.keys().filter(is_inside).collect();
    let units: Vec<_> = all.units.keys().filter(is_inside).collect();
    let number = modules.len() + units.len();
    if folder.is_empty() || number == 0 || number > MOST_IN_FULL {
        return overview(view, folder, files);
    }
    let modules = modules
        .into_iter()
        .map(|place| module(view, place, &all.modules[place]));
    let units = units.into_iter().map(|place| unit(view, &all.units[place]));
    modules.chain(units).collect::<Vec<_>>().join("\n\n")
}

/// What is known about the relations between these files.
pub fn connections<'a>(view: &View<'a>) -> &'a InfraGraph {
    &view.known.infrastructure.connections
}

pub fn folder_of(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(folder, _)| folder)
}

fn is_in(place: &str, folder: &str) -> bool {
    let rest = place.strip_prefix(folder);
    folder.is_empty() || rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// The folders of the files that use something in this folder.
pub fn users(view: &View<'_>, folder: &str) -> String {
    let files = view.files(folder).into_iter();
    let files = files.filter(|file| folder_of(&file.path) == folder);
    let users = files.flat_map(|file| view.graph.users(&file.path));
    let folders: BTreeSet<_> = users
        .map(folder_of)
        .filter(|user| *user != folder)
        .collect();
    list(folders.into_iter().map(|user| view.shown(user)), MOST_FILES)
}

fn overview(view: &View<'_>, folder: &str, files: &[&AnalysedFile]) -> String {
    let (mut applied, mut shared, mut unclear) = (Vec::new(), Vec::new(), Vec::new());
    let modules = connections(view).modules.iter();
    for (place, module) in modules.filter(|(place, _)| is_in(place, folder)) {
        let users = users(view, place);
        let kind = if !users.is_empty() {
            &mut shared
        } else if module.state.is_some() || !module.providers.is_empty() {
            &mut applied
        } else {
            &mut unclear
        };
        kind.push(in_one_line(view, place, module, &users));
    }
    Card::new(heading(view, folder, files))
        .line("Applied by itself", lines(applied))
        .line("Shared modules", lines(shared))
        .line(
            "Modules that nobody here uses, without a state or provider",
            lines(unclear),
        )
        .line(
            "Units of Terragrunt, those that others need first",
            lines(order(view, folder)),
        )
        .line("Other files", lines(others(view, files)))
        .line("Open security issues", lines(dangers(view, files)))
        .line("Not in this", NOT_IN_THIS)
        .finish()
}

fn lines(mut all: Vec<String>) -> String {
    let more = all.len().saturating_sub(MOST_PLACES);
    all.truncate(MOST_PLACES);
    if more > 0 {
        all.push(format!("and {more} more. Name a folder to see them"));
    }
    all.into_iter().map(|line| format!("\n  {line}")).collect()
}

fn heading(view: &View<'_>, folder: &str, files: &[&AnalysedFile]) -> String {
    let files = count(files.len(), "file");
    format!("{}/ ({files} of infrastructure)", view.shown(folder))
}

fn in_one_line(view: &View<'_>, place: &str, module: &TerraformModule, users: &str) -> String {
    let mut facts = vec![count(module.resources.len(), "resource")];
    facts.extend(module.state.iter().map(|state| format!("state in {state}")));
    if !users.is_empty() {
        facts.push(format!("used by {users}"));
    }
    let sources: BTreeSet<_> = module
        .calls
        .iter()
        .map(|call| call.source.clone())
        .collect();
    if !sources.is_empty() {
        facts.push(format!("uses {}", list(sources, MOST_NAMED)));
    }
    format!("{} ({})", view.shown(place), facts.join("; "))
}

/// The units in the order in which they can be applied. Each line only needs units of the lines before.
fn order(view: &View<'_>, folder: &str) -> Vec<String> {
    let units = &connections(view).units;
    let mut waiting: BTreeMap<_, BTreeSet<_>> = units
        .iter()
        .map(|(place, unit)| {
            let needed = unit.dependencies.iter();
            let needed = needed.filter_map(|one| one.target.as_ref());
            (
                place,
                needed.filter(|one| units.contains_key(*one)).collect(),
            )
        })
        .collect();
    let mut lines = Vec::new();
    let named = |places: &[&String]| {
        let places = places.iter().filter(|place| is_in(place, folder));
        list(places.map(|place| view.shown(place)), MOST_PLACES)
    };
    while !waiting.is_empty() {
        let ready = waiting.iter().filter(|(_, needed)| needed.is_empty());
        let ready: Vec<_> = ready.map(|(place, _)| *place).collect();
        if ready.is_empty() {
            let rest: Vec<_> = waiting.into_keys().collect();
            lines.push(format!("In a loop, or after one: {}", named(&rest)));
            break;
        }
        waiting.retain(|place, _| !ready.contains(place));
        for needed in waiting.values_mut() {
            needed.retain(|place| !ready.contains(place));
        }
        lines.push(named(&ready));
    }
    lines.retain(|line| !line.is_empty());
    let numbered = lines.into_iter().enumerate();
    numbered
        .map(|(at, line)| format!("{}. {line}", at + 1))
        .collect()
}

/// What is neither a module nor a unit, by its technology.
fn others(view: &View<'_>, files: &[&AnalysedFile]) -> Vec<String> {
    let mut by_technology = BTreeMap::<_, Vec<&str>>::new();
    for file in files {
        let name = file.technology().unwrap_or_default();
        if !["Terraform", "Terragrunt"].contains(&name) {
            by_technology.entry(name).or_default().push(&file.path);
        }
    }
    let lines = by_technology.into_iter();
    lines
        .map(|(name, paths)| format!("{name}: {}", view.list(paths, MOST_FILES)))
        .collect()
}

/// The worst first.
fn dangers(view: &View<'_>, files: &[&AnalysedFile]) -> Vec<String> {
    let mut all = Vec::new();
    for file in files {
        for issue in file.issues().iter().filter(|issue| issue.is_dangerous()) {
            let (path, line) = (view.shown(&file.path), issue.lines().0);
            let text = format!("{path}:{line} {}", issue.reason());
            all.push((Reverse(issue.severity()), text));
        }
    }
    all.sort();
    let more = all.len().saturating_sub(MOST_ISSUES);
    let shown = all.into_iter().take(MOST_ISSUES);
    let mut shown: Vec<_> = shown.map(|(_, text)| text).collect();
    if more > 0 {
        shown.push(format!("{more} more, ask repo_health about their folders"));
    }
    shown
}
