//! What did a change make worse?
//!
//! Each file is compared with its text before the change. Both are measured with what is known about the project now, so only the
//! text makes a difference.

use std::collections::{BTreeMap, BTreeSet};

use rusty_code_analysis::metrics::{language_of, measure_file};
use rusty_guidelines::{retain_introduced, ChangedLines, Violation};
use similar::{ChangeTag, TextDiff};

use crate::analysis::{judge::Judge, AnalysedFile, Issue};

use super::{
    graph::text,
    health::{how_to_improve, judged, written, Advice},
    text::{list, score},
    view::View,
};

/// So many points must be lost before it is worth another round. Nearly every change moves a score a little.
const WORSE: f64 = 0.5;

/// A file with this score is not mentioned, whatever it had before.
const GOOD: f64 = 7.0;

const MOST_PROBLEMS: usize = 5;
const MOST_FILES: usize = 10;
const MOST_LINES: usize = 10;

/// A file before and after a change.
pub struct Change {
    /// In the repository.
    pub path: String,
    /// `None` when it is new.
    pub before: Option<Vec<u8>>,
    pub after: Vec<u8>,
}

/// `None` when nothing is worse.
pub fn say(view: &View<'_>, changes: &[Change]) -> Option<String> {
    let judge = view.known.judge();
    let mut advice = Advice::new();
    let files = changes.iter().filter_map(|change| {
        let mut lines = less_healthy(view, &judge, change, &mut advice);
        lines.extend(broken(view, change));
        (!lines.is_empty()).then(|| format!("{}\n{}", view.shown(&change.path), lines.join("\n")))
    });
    let mut files: Vec<_> = files.take(MOST_FILES).collect();
    if files.is_empty() {
        return None;
    }
    files.extend(how_to_improve(&advice));
    Some(files.join("\n\n"))
}

/// The score, and the issues that cost more than before. Empty when it did not get worse.
fn less_healthy(
    view: &View<'_>,
    judge: &Judge<'_>,
    change: &Change,
    advice: &mut Advice,
) -> Vec<String> {
    let after = judged(judge, &change.path, &change.after).filter(|after| !after.is_test);
    let Some(after) = after else {
        return Vec::new();
    };
    // A language that is not measured is never worse.
    let now = after.health().unwrap_or(GOOD);
    let before = change.before.as_deref();
    let before = before.and_then(|text| judged(judge, &change.path, text));
    let was = before.as_ref().and_then(AnalysedFile::health);
    let issues = new_issues(&after, before.as_ref());
    let is_worse = now < GOOD && was.is_none_or(|was| was - now >= WORSE);
    // One open door in a good file costs few points.
    if !is_worse && !issues.iter().any(Issue::is_dangerous) {
        return Vec::new();
    }
    let was = was.map_or("a new file".into(), |was| format!("it was {was:.1}"));
    let heading = format!("- Code health: {}, {was}", score(now));
    let issues = issues
        .iter()
        .map(|issue| format!("- {}", written(view, issue, advice)));
    [heading].into_iter().chain(issues).collect()
}

/// The issues that cost more now, the worst first.
fn new_issues<'a>(after: &'a AnalysedFile, before: Option<&AnalysedFile>) -> Vec<Issue<'a>> {
    let before = before.map(AnalysedFile::issues).unwrap_or_default();
    let more = |issue: &Issue<'_>| {
        let same = before.iter().filter(|old| old.is_same(issue));
        issue.points - same.map(|old| old.points).sum::<f64>()
    };
    let mut issues = after.issues();
    // How often a file changes is nothing that the agent can correct.
    issues.retain(|issue| !issue.is_history() && more(issue) > 0.);
    issues.sort_by(|one, other| more(other).total_cmp(&more(one)));
    issues.truncate(MOST_PROBLEMS);
    issues
}

/// The rules of the project that the change breaks.
fn broken(view: &View<'_>, change: &Change) -> Vec<String> {
    let before = change
        .before
        .as_deref()
        .and_then(|text| str::from_utf8(text).ok());
    let Ok(after) = str::from_utf8(&change.after) else {
        return Vec::new();
    };
    let had = before
        .map(|text| check(view, &change.path, text))
        .unwrap_or_default();
    let had: BTreeSet<_> = had.iter().map(limit).collect();
    // A limit counts when it was kept before, and any other rule when it is broken in a changed line.
    let now = check(view, &change.path, after).into_iter();
    let (limits, others): (Vec<_>, Vec<_>) = now.partition(|one| one.kind == "metric");
    let limits = limits.into_iter().filter(|one| !had.contains(&limit(one)));
    // One rule can be broken in many lines.
    let mut lines_of = BTreeMap::<String, Vec<String>>::new();
    for one in limits.chain(retain_introduced(others, &changed_lines(before, after))) {
        let lines = match (one.start_line, one.end_line) {
            (first, last) if first == last => first.to_string(),
            (first, last) => format!("{first}-{last}"),
        };
        lines_of.entry(rule(&one)).or_default().push(lines);
    }
    let broken = lines_of.into_iter().take(MOST_PROBLEMS);
    let broken =
        broken.map(|(rule, lines)| format!("- {rule} Lines: {}.", list(lines, MOST_LINES)));
    broken.collect()
}

fn check(view: &View<'_>, path: &str, source: &str) -> Vec<Violation> {
    let measured = language_of(path);
    let measured = measured.and_then(|language| {
        let measured = measure_file(&language, path, source.as_bytes());
        measured.ok()
    });
    let imports = view.graph.imports(path).filter_map(|edge| {
        let start = edge.fact.span.start.min(source.len());
        let lines = source.as_bytes()[..start]
            .iter()
            .filter(|byte| **byte == b'\n')
            .count();
        let line = u32::try_from(lines + 1).ok()?;
        Some((text(edge.resolution.target_file()?), line))
    });
    let imports: Vec<_> = imports.collect();
    view.known
        .rules
        .broken(path, source, measured.as_ref(), &imports)
}

fn changed_lines(before: Option<&str>, after: &str) -> ChangedLines {
    let Some(before) = before else {
        return ChangedLines::new_file();
    };
    let difference = TextDiff::from_lines(before, after);
    let added = difference
        .iter_all_changes()
        .filter(|line| line.tag() == ChangeTag::Insert);
    let added = added.filter_map(|line| u32::try_from(line.new_index()? + 1).ok());
    ChangedLines {
        ranges: added.map(|line| (line, line)).collect(),
        base_line_count: u32::try_from(before.lines().count()).ok(),
    }
}

/// Which limit is broken where, without how much.
fn limit(broken: &Violation) -> String {
    broken
        .message
        .replace(|letter: char| letter.is_ascii_digit(), "")
}

fn rule(broken: &Violation) -> String {
    let fix = broken.fix.as_ref().map(|fix| format!(" {fix}"));
    let what = broken.message.trim_end_matches('.');
    format!("Rule {}: {what}.{}", broken.rule, fix.unwrap_or_default())
}
