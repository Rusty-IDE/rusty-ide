//! Is it better or worse now?

use std::collections::BTreeMap;

use rusty_repo_model::repository_intelligence::RootRelativePath;

use crate::analysis::{judge::Judge, measure::Measured, AnalysedFile, Issue};

use super::{
    folder::hardest,
    text::{count, list, score, Card},
    view::View,
    Before,
};

/// The most issues of one file, and of the whole repository.
const MOST_ISSUES: usize = 8;
const MOST_FIRST: usize = 10;
const MOST_FILES: usize = 20;

/// Scores that differ by less are the same.
const SAME: f64 = 0.05;

/// What helps against each kind of issue that was named.
pub type Advice = BTreeMap<String, &'static str>;

pub fn say(view: &View<'_>, paths: &[String], before: &Before) -> String {
    let judge = (!before.is_empty()).then(|| view.known.judge());
    let mut advice = Advice::new();
    let answers = paths.iter().map(|path| {
        let files = view.files(path);
        match (view.file(path), &judge) {
            (Some(file), Some(judge)) => {
                let text = before.get(path).and_then(Option::as_deref);
                let before = text.and_then(|text| judged(judge, path, text));
                of_file(view, file, before.as_ref(), &mut advice)
            }
            _ if files.is_empty() => view.no_code(path),
            _ if path.is_empty() => of_repository(view, &files, &mut advice),
            _ => of_folder(view, path, &files),
        }
    });
    let mut answers: Vec<_> = answers.collect();
    answers.extend(how_to_improve(&advice));
    answers.join("\n\n")
}

/// Another text of a file with its score.
pub fn judged(judge: &Judge<'_>, path: &str, text: &[u8]) -> Option<AnalysedFile> {
    let place = RootRelativePath::new(path).ok()?;
    Some(judge.look_at(Measured::new(place, text)))
}

pub fn how_to_improve(advice: &Advice) -> Option<String> {
    let lines = advice
        .iter()
        .map(|(kind, how)| format!("\n- {kind}: {how}"));
    (!advice.is_empty()).then(|| format!("How to improve:{}", lines.collect::<String>()))
}

/// A file now and at the last commit.
fn of_file(
    view: &View<'_>,
    file: &AnalysedFile,
    before: Option<&AnalysedFile>,
    advice: &mut Advice,
) -> String {
    let path = view.shown(&file.path);
    let Some(now) = file.health() else {
        return format!("{path} is not measured, because its language is not known.");
    };
    let was = before.and_then(AnalysedFile::health);
    let change = match was {
        None => "new since the last commit".into(),
        Some(was) if (now - was).abs() < SAME => "the same as at the last commit".into(),
        Some(was) => {
            let how = if now > was { "better" } else { "worse" };
            format!("{how} than at the last commit, when it was {was:.1}")
        }
    };
    let issues = file.issues();
    let solved = before.map(AnalysedFile::issues).unwrap_or_default();
    let solved = solved
        .iter()
        .filter(|old| !issues.iter().any(|now| now.is_same(old)));
    let solved = solved.map(|old| {
        let place = old.place().map(|place| format!(" in {place}"));
        old.name() + &place.unwrap_or_default()
    });
    let named = issues.iter().take(MOST_ISSUES);
    let named = named.map(|issue| format!("\n- {}", written(view, issue, advice)));
    let named: String = named.collect();
    Card::new(format!("{path}: {}, {change}", score(now)))
        .line("Solved", list(solved, MOST_ISSUES))
        .finish()
        + &named
}

/// Remembers what helps against it.
pub fn written(view: &View<'_>, issue: &Issue<'_>, advice: &mut Advice) -> String {
    advice.insert(issue.name(), issue.how_to_fix());
    let (first, last) = issue.lines();
    let place = if issue.is_history() {
        // It is about how the file changes, not about lines.
        "Whole file".into()
    } else {
        format!("Lines {first}-{last}")
    };
    format!("{place}, {}: {}", issue.name(), view.reason(issue))
}

fn of_folder(view: &View<'_>, path: &str, files: &[&AnalysedFile]) -> String {
    let hardest = match &*hardest(view, files, MOST_FILES) {
        "" => "nothing, all of it is good".into(),
        hardest => hardest.to_owned(),
    };
    Card::new(format!(
        "{}/ ({})",
        view.shown(path),
        count(files.len(), "file")
    ))
    .line("Hardest to change", hardest)
    .finish()
}

/// What to improve first: what costs most, in files that change often and are used by many.
fn of_repository(view: &View<'_>, files: &[&AnalysedFile], advice: &mut Advice) -> String {
    let code = files.iter().filter(|file| !file.is_test);
    let issues = code.flat_map(|file| file.issues().into_iter().map(move |issue| (*file, issue)));
    let mut issues: Vec<_> = issues.filter(|(_, issue)| !issue.is_history()).collect();
    let weight = |(file, issue): &(&AnalysedFile, Issue<'_>)| {
        let often = if file.is_hotspot() { 2. } else { 1. };
        issue.points * often * (1. + f64::from(file.users).ln_1p())
    };
    issues.sort_by(|one, other| weight(other).total_cmp(&weight(one)));
    let average = view.known.average(files);
    let average = average.map_or_else(|| "not measured".into(), score);
    let heading = format!(
        "{}: {average}, {}",
        view.shown(""),
        count(issues.len(), "issue")
    );
    let first = issues.iter().take(MOST_FIRST).map(|(file, issue)| {
        let issue = written(view, issue, advice);
        format!("\n- {}: {issue}", view.shown(&file.path))
    });
    let first: String = first.collect();
    let rules = view.known.rules.problem.as_deref();
    let rules = rules.map(|why| format!("could not be read, so they are not used: {why}"));
    let card = Card::new(heading)
        .line("The rules in .rusty/guidelines", rules.unwrap_or_default())
        .line("Hardest to change", hardest(view, files, MOST_FIRST))
        .finish();
    if first.is_empty() {
        return card;
    }
    format!("{card}\nImprove first:{first}")
}
