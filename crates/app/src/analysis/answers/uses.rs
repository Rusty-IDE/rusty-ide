//! Where a name is used.
//!
//! It looks for the word, because that finds every use in every language, also in text that is no import. What it cannot say is
//! whether two things only have the same name, so it says which files are connected and which are not.

use std::{collections::BTreeSet, fs};

use super::{
    text::{count, list, Card},
    view::View,
};

/// So many files are named with their lines, and so many lines of each.
const MOST_FILES: usize = 25;
const MOST_LINES: usize = 6;

/// So many files that may mean something else are named.
const MOST_OTHERS: usize = 8;

/// A file with the name in it, and on which lines.
struct Use<'a> {
    path: &'a str,
    lines: Vec<usize>,
}

/// The uses of each name of the files `changed`. `connected` are the files that depend on those.
pub fn say(
    view: &View<'_>,
    names: &[String],
    changed: &BTreeSet<&str>,
    connected: &BTreeSet<&str>,
) -> Vec<String> {
    let files = view.files("").into_iter().filter_map(|file| {
        let text = fs::read_to_string(view.full(&file.path)).ok()?;
        Some((&*file.path, text))
    });
    let files: Vec<_> = files.collect();
    let of_name = |name: &String| {
        let used = files.iter().filter_map(|(path, text)| {
            let lines = lines_with(text, name);
            (!lines.is_empty()).then_some(Use { path, lines })
        });
        let (own, others): (Vec<_>, Vec<_>) = used.partition(|used| changed.contains(used.path));
        if own.is_empty() {
            return format!("`{name}` is not in the files you named. Name the file that has it.");
        }
        let (sure, unsure): (Vec<_>, Vec<_>) = others
            .into_iter()
            .partition(|used| connected.contains(used.path));
        Card::new(format!("`{name}`"))
            .line("In the files you named", places(view, &own))
            .line("Used by files that depend on them", used_by(view, &sure))
            .line(
                "The same word in files without a known connection, so look before you rely on it",
                list(unsure.iter().map(|used| place(view, used)), MOST_OTHERS),
            )
            .finish()
    };
    names.iter().map(of_name).collect()
}

fn used_by(view: &View<'_>, used: &[Use<'_>]) -> String {
    if used.is_empty() {
        return "none".into();
    }
    let lines = used.iter().map(|used| used.lines.len()).sum();
    let (lines, files) = (count(lines, "line"), count(used.len(), "file"));
    format!("{lines} in {files}: {}", places(view, used))
}

fn places(view: &View<'_>, used: &[Use<'_>]) -> String {
    list(used.iter().map(|used| place(view, used)), MOST_FILES)
}

/// `src/a.rs:3,8`.
fn place(view: &View<'_>, used: &Use<'_>) -> String {
    let shown: Vec<_> = used.lines.iter().take(MOST_LINES).collect();
    let shown = shown.iter().map(ToString::to_string).collect::<Vec<_>>();
    let more = if used.lines.len() > MOST_LINES {
        ",…"
    } else {
        ""
    };
    format!("{}:{}{more}", view.shown(used.path), shown.join(","))
}

/// The numbers of the lines that have this word.
fn lines_with(text: &str, word: &str) -> Vec<usize> {
    let lines = (1..).zip(text.lines());
    let with_word = lines.filter(|(_, line)| has_word(line, word));
    with_word.map(|(number, _)| number).collect()
}

fn has_word(line: &str, word: &str) -> bool {
    let is_part = |letter: char| letter.is_alphanumeric() || letter == '_';
    line.match_indices(word).any(|(start, _)| {
        let before = line[..start].chars().next_back();
        let after = line[start + word.len()..].chars().next();
        !before.is_some_and(is_part) && !after.is_some_and(is_part)
    })
}
