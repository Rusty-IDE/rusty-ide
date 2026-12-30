//! Writes the message with which the agent improves a file.

use std::path::Path;

use crate::analysis::AnalysedFile;

use super::Issue;

/// So many issues are enough for one message. The most expensive ones are taken.
const MOST: usize = 10;

const OF_CODE: &str = "\nRead the code first. When something is no real problem, leave it and say why. Look who uses a function before \
                       you change how it is called. Change nothing else, and run the tests at the end.";

const OF_INFRASTRUCTURE: &str = "\nRead the file first, and those that belong to it. When something is no real problem, leave it and say \
                                 why. Say what will be different where it runs. Change nothing else. Check the result with the tools \
                                 of the project, but apply and deploy nothing.";

/// The skill of the agent that improves such a file.
pub fn skill_to_fix(file: &AnalysedFile) -> &'static str {
    match file.runs_on {
        Some(_) => "infrastructure",
        None => "refactor",
    }
}

/// Asks to solve one issue, or all of them. `path` is how the agent finds the file.
pub fn ask_to_fix(file: &AnalysedFile, path: &Path, only: Option<&str>) -> String {
    let mut issues = file.issues();
    issues.retain(|issue| only.is_none_or(|only| issue.id() == only));
    let count = issues.len();
    issues.truncate(MOST);
    let path = path.display();
    let mut text = match file.technology() {
        Some(technology) => format!("Improve `{path}` ({technology}).\n\n"),
        None => format!("Improve the code in `{path}`. What it does stays the same.\n\n"),
    };
    if let Some(health) = file.health() {
        let users = match file.users {
            _ if file.runs_on.is_some() => "",
            1 => ", and 1 file imports it",
            count => &format!(", and {count} files import it"),
        };
        text += &format!("Its health is {health:.1} of 10{users}.");
    }
    text += " This was found:\n\n";
    for (number, issue) in issues.iter().enumerate() {
        text += &format!("{}. {}", number + 1, describe(issue));
    }
    if count > MOST {
        text += &format!("\n{} smaller issues are left out.\n", count - MOST);
    }
    text += if file.runs_on.is_some() {
        OF_INFRASTRUCTURE
    } else {
        OF_CODE
    };
    if issues.iter().any(Issue::is_history) {
        text += " What the file loses for its history does not come back by editing it. Say what in the code makes it change so \
                 often, and improve that.";
    }
    text
}

fn describe(issue: &Issue<'_>) -> String {
    let (first, last) = issue.lines();
    let place = issue.place().map(|place| format!(" in `{place}`"));
    let lines = (!issue.is_whole_file()).then(|| format!(", lines {first} to {last}"));
    format!(
        "**{}**{}{}: {}\n   How to fix it: {}\n",
        issue.name(),
        place.unwrap_or_default(),
        lines.unwrap_or_default(),
        issue.reason(),
        issue.how_to_fix()
    )
}
