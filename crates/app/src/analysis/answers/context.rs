//! What is this, and is it risky to touch?

use std::collections::BTreeSet;

use rusty_code_analysis::metrics::{FileMetrics, FunctionKind, FunctionMetrics};
use rusty_infra_analysis::InfraKind;

use crate::analysis::{AnalysedFile, RunsOn};

use super::{
    folder,
    graph::text,
    text::{count, list, score, Card},
    view::View,
};

const MOST_DEFINED: usize = 40;
const MOST_FILES: usize = 15;
const MOST_OTHERS: usize = 8;

/// Below this score, and from so many corrected mistakes on, a file needs care.
const LOW_SCORE: f64 = 5.5;
const MANY_FIXES: u32 = 2;

pub fn say(view: &View<'_>, paths: &[String]) -> String {
    let answers = paths.iter().map(|path| {
        let files = view.files(path);
        match view.file(path) {
            Some(file) => about_file(view, file),
            None if files.is_empty() => view.no_code(path),
            None => folder::say(view, path, &files),
        }
    });
    answers.collect::<Vec<_>>().join("\n\n")
}

fn about_file(view: &View<'_>, file: &AnalysedFile) -> String {
    let path = &*file.path;
    let partners = view.partners(path).map(|pair| {
        let partner = view.shown(text(&pair.partner));
        format!("{partner} ({} times)", pair.support)
    });
    let lines = count(file.lines() as usize, "line");
    let defines = file.metrics.as_deref().map(defines).unwrap_or_default();
    Card::new(format!("{} ({lines}{})", view.shown(path), what(file)))
        .line("Careful", risks(file).join(", "))
        .line("Rules for it", rules(view, path))
        .line("Defines", defines)
        .line("Uses", view.list(view.graph.used(path), MOST_FILES))
        .line(
            "Uses from outside",
            list(view.graph.libraries(path), MOST_OTHERS),
        )
        .line("Used by", used_by(view, file))
        .line("Offers", list(view.offers([path]), MOST_OTHERS))
        .line(
            "Connected by a framework",
            list(connected(view, path), MOST_OTHERS),
        )
        .line("Tests", view.list(view.graph.tests_of(path), MOST_OTHERS))
        .line("Usually changes with", list(partners, MOST_OTHERS))
        .line("History", history(view, file))
        .line("Code health", health(view, file))
        .finish()
}

fn what(file: &AnalysedFile) -> String {
    match file.technology() {
        Some(technology) => format!(", {technology}"),
        None if file.is_test => " of code, a test".into(),
        None => " of code".into(),
    }
}

fn used_by(view: &View<'_>, file: &AnalysedFile) -> String {
    let users = view.graph.users(&file.path);
    match users.len() {
        0 if file.runs_on.is_some_and(is_connected) => "nothing in this repository".into(),
        // Nobody knows.
        0 if file.runs_on.is_some() => String::new(),
        0 => "nothing that imports it".into(),
        number => format!(
            "{}: {}",
            count(number, "file"),
            view.list(users, MOST_FILES)
        ),
    }
}

/// Whether it is known who uses such a file.
fn is_connected(file: RunsOn) -> bool {
    matches!(file.kind, InfraKind::Terraform | InfraKind::Terragrunt)
}

/// Why a change of this file needs care.
pub fn risks(file: &AnalysedFile) -> Vec<String> {
    let mut risks = Vec::new();
    if file.is_hotspot() {
        risks.push("it changes more than most files".into());
    }
    let fixes = file
        .changes
        .as_ref()
        .map_or(0, |changes| changes.fix_commits);
    if fixes >= MANY_FIXES {
        risks.push(format!("{fixes} commits corrected mistakes in it"));
    }
    if file.health().is_some_and(|score| score < LOW_SCORE) {
        let why = if file.runs_on.is_some() {
            "it has many or dangerous issues"
        } else {
            "its code is hard to change"
        };
        risks.push(why.into());
    }
    risks
}

fn rules(view: &View<'_>, path: &str) -> String {
    let rules = &view.known.rules;
    let style = rules
        .style(path)
        .map(|file| format!("Read {}.", view.place(&file)));
    let words = rules.in_words(path).into_iter().map(Into::into);
    words.chain(style).collect::<Vec<_>>().join(" ")
}

/// Its classes and functions with their lines.
fn defines(code: &FileMetrics) -> String {
    let classes = code.classes.iter();
    let classes = classes.map(|class| (class.start_line, class.end_line, &class.name));
    // `const Button = () => …` counts, a callback inside of something does not.
    let is_named = |one: &&FunctionMetrics| {
        one.kind != FunctionKind::Closure || is_outside(one, &code.functions)
    };
    let functions = code.functions.iter().filter(is_named);
    let functions = functions.map(|one| (one.start_line, one.end_line, &one.qualified_name));
    let mut all: Vec<_> = classes.chain(functions).collect();
    all.sort_unstable();
    let all = all.into_iter();
    list(
        all.map(|(from, to, name)| format!("{name} {from}-{to}")),
        MOST_DEFINED,
    )
}

fn is_outside(one: &FunctionMetrics, all: &[FunctionMetrics]) -> bool {
    let holds = |other: &FunctionMetrics| {
        other.start_line < one.start_line && one.end_line <= other.end_line
    };
    !all.iter().any(holds)
}

/// Files that a framework connects with this one, although neither imports the other.
fn connected<'a>(view: &View<'a>, path: &'a str) -> BTreeSet<String> {
    let mut imported = view.graph.used(path);
    imported.extend(view.graph.users(path));
    let others = view.relations(path).filter_map(|one| {
        let (from, to) = (text(&one.from), text(one.to.as_ref()?));
        let other = if from == path { to } else { from };
        let is_new = other != path && !imported.contains(other);
        is_new.then(|| format!("{} ({})", view.shown(other), one.label))
    });
    others.collect()
}

fn history(view: &View<'_>, file: &AnalysedFile) -> String {
    let mut all = view
        .history()
        .into_iter()
        .flat_map(|history| &history.churn);
    let Some(changes) = all.find(|one| text(&one.file) == file.path) else {
        return String::new();
    };
    let commits = count(changes.commits as usize, "commit");
    let owner = file.changes.as_ref().and_then(|changes| {
        let share = changes.owner_share_per_mille / 10;
        Some(format!(", {share}% by {}", changes.owner.as_ref()?.name))
    });
    commits + &owner.unwrap_or_default()
}

fn health(view: &View<'_>, file: &AnalysedFile) -> String {
    let worst = file
        .issues()
        .first()
        .map(|worst| format!(". {}", view.reason(worst)));
    let health = file.health().map(score);
    health.map_or(String::new(), |health| health + &worst.unwrap_or_default())
}
