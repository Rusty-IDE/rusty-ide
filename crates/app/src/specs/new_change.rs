//! Begins a change: a folder with the first two files.

use std::{
    fs,
    path::{Path, PathBuf},
};

use jiff::ZonedDateTime;

use crate::{
    git::Order,
    library::{file_name, write_new},
};

/// A name that is longer would not fit into a list of branches.
const LONGEST_NAME: usize = 48;
/// In the archive, a name begins with the day like this.
const DAY: &str = "2026-12-30-";

/// What the user wants to change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewChange {
    pub title: String,
    /// Why, and what will be different. It can be empty.
    pub why: String,
    /// Build it on a Git branch of its own.
    pub on_branch: bool,
}

impl NewChange {
    fn branch(&self, name: &str) -> Option<String> {
        self.on_branch.then(|| format!("spec/{name}"))
    }

    pub(super) fn branch_order(&self, name: &str) -> Option<Order> {
        self.branch(name).map(Order::Create)
    }
}

/// The next number and the title, such as `0004-photo-albums`.
pub fn name(specs: &Path, title: &str) -> Result<String, String> {
    let numbers = |place, before: usize| {
        let folders = fs::read_dir(specs.join(place)).into_iter().flatten();
        folders.filter_map(move |one| {
            let name = one.ok()?.file_name().into_string().ok()?;
            let (number, _) = name.get(before..)?.split_once('-')?;
            number.parse::<u32>().ok()
        })
    };
    let used = numbers("changes", 0).chain(numbers("archive", DAY.len()));
    let next = used.max().unwrap_or(0) + 1;
    let short: String = file_name(title)?.chars().take(LONGEST_NAME).collect();
    Ok(format!("{next:04}-{}", short.trim_end_matches('-')))
}

/// Writes the files, also those about the project when they are missing. Says where the change is.
pub fn write(specs: &Path, name: &str, new: &NewChange) -> Result<PathBuf, String> {
    for (file, text) in [
        ("README.md", include_str!("first_files/README.md")),
        ("project.md", include_str!("first_files/project.md")),
    ] {
        let file = specs.join(file);
        if !file.exists() {
            write_new(&file, text)?;
        }
    }
    let folder = specs.join("changes").join(name);
    write_new(&folder.join("change.md"), &change(name, new))?;
    write_new(&folder.join("spec.md"), &spec(new))?;
    Ok(folder)
}

fn change(name: &str, new: &NewChange) -> String {
    let (id, _) = name.split_once('-').unwrap_or((name, ""));
    let (title, today) = (one_line(&new.title), ZonedDateTime::now().date());
    let branch = new.branch(name);
    let branch = branch.map_or(String::new(), |branch| format!("branch: {branch}\n"));
    format!(
        "---\nid: \"{id}\"\ntitle: {title}\nstatus: draft\ncreated: {today}\n{branch}capabilities: []\n---\n\
         # {title}\n\n## History\n- {today} Created.\n"
    )
}

/// The agent writes the rest.
fn spec(new: &NewChange) -> String {
    let why = new.why.trim();
    let why = if why.is_empty() {
        "Not written yet."
    } else {
        why
    };
    format!("# {}\n\n## Why\n\n{why}\n", one_line(&new.title))
}

fn one_line(title: &str) -> String {
    title.split_whitespace().collect::<Vec<_>>().join(" ")
}
