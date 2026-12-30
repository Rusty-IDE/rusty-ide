//! Is all of this code good enough? For a goal that names a score.
//!
//! It counts everything and names what is left out, because a goal is only reached when nothing is forgotten.

use crate::analysis::AnalysedFile;

use super::{
    text::{count, Card},
    view::View,
};

/// The most files that are named.
const MOST: usize = 50;

pub fn say(view: &View<'_>, paths: &[String], at_least: f64) -> String {
    let answers = paths.iter().map(|path| match &view.files(path)[..] {
        [] => view.no_code(path),
        files => measured(view, path, files, at_least),
    });
    answers.collect::<Vec<_>>().join("\n\n")
}

fn measured(view: &View<'_>, path: &str, files: &[&AnalysedFile], at_least: f64) -> String {
    let (tests, code): (Vec<_>, Vec<_>) = files.iter().copied().partition(|file| file.is_test);
    let (scored, unknown): (Vec<_>, Vec<_>) =
        code.into_iter().partition(|file| file.health().is_some());
    let mut below: Vec<_> = scored
        .iter()
        .filter(|file| rounded(file) < at_least)
        .collect();
    below.sort_by(|one, other| one.compare(other));

    let (shown, all) = (view.shown(path), count(scored.len(), "file"));
    let heading = match (scored.len(), below.len()) {
        (0, _) => format!("{shown}: no code in it can be measured"),
        (_, 0) => format!("{shown}: none of {all} is below {at_least}"),
        (_, below) => format!("{shown}: {below} of {all} below {at_least}"),
    };
    let average = view.known.average(&scored);
    let average = average.map(|average| format!("{average:.2} of 10, where long files count more"));
    // The user sees another number for all of it, and may compare them.
    let of_tab = view.known.average(files).filter(|_| path.is_empty());
    let of_tab = of_tab.map(|average| format!("{average:.2} of 10"));
    let left_out = [
        (tests.len(), "test file", ""),
        (unknown.len(), "file", " in a language that is not measured"),
    ];
    let left_out = left_out.into_iter().filter(|(number, ..)| *number > 0);
    let left_out: Vec<_> = left_out
        .map(|(number, what, why)| count(number, what) + why)
        .collect();
    Card::new(heading)
        .line("Average", average.unwrap_or_default())
        .line(
            "Average with tests, as in the tab Code Health",
            of_tab.unwrap_or_default(),
        )
        .line("Not counted", left_out.join("; "))
        .finish()
        + &listed(view, &below, at_least)
}

fn listed(view: &View<'_>, below: &[&&AnalysedFile], at_least: f64) -> String {
    if below.is_empty() {
        return String::new();
    }
    let mut text = format!("\nBelow {at_least}, worst first:");
    for file in below.iter().take(MOST) {
        text += &format!("\n- {}: {:.2}", view.shown(&file.path), rounded(file));
    }
    if below.len() > MOST {
        text += &format!("\n- and {} more", below.len() - MOST);
    }
    text
}

/// The same digits as in the answer, so that a file with 7.00 is never below 7.
fn rounded(file: &AnalysedFile) -> f64 {
    (file.health().unwrap_or_default() * 100.).round() / 100.
}
