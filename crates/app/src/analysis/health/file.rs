//! What there is to say about one file.

use std::cmp::{Ordering, Reverse};

use rusty_code_analysis::metrics::FunctionMetrics;
use rusty_code_health::{Band, Category, FileHealth, Finding};

use crate::analysis::AnalysedFile;

use super::{advice::how_to_fix, of_infrastructure};

/// Something that is wrong with a file.
pub struct Issue<'a> {
    pub(super) finding: &'a Finding,
    /// How much the score loses because of it.
    pub points: f64,
}

impl AnalysedFile {
    /// From 1 to 10. `None` when nobody can measure its language.
    pub fn health(&self) -> Option<f64> {
        Some(self.score.as_ref()?.defect.score)
    }

    /// The same in a word.
    pub fn band(&self) -> Option<Band> {
        self.health().map(Band::of)
    }

    /// Such as "Terraform". `None` for code.
    pub fn technology(&self) -> Option<&'static str> {
        self.runs_on.map(|one| of_infrastructure::name(one.kind))
    }

    /// Its lines without empty ones and comments.
    pub fn lines(&self) -> u32 {
        let of_code = self.metrics.as_ref().map(|metrics| metrics.nloc);
        let lines = of_code.or_else(|| Some(self.runs_on?.lines));
        lines.unwrap_or_default()
    }

    /// Whether it changes more often than most, also in the last time.
    pub fn is_hotspot(&self) -> bool {
        self.changes.as_ref().is_some_and(|changes| changes.hotspot)
    }

    /// The one that costs most is first.
    pub fn issues(&self) -> Vec<Issue<'_>> {
        let points = |finding: &Finding| {
            let points = self.score.as_ref()?.impacts.get(&finding.id);
            points.copied()
        };
        let issues = self.findings.iter().map(|finding| Issue {
            finding,
            points: points(finding).unwrap_or_default(),
        });
        let mut issues: Vec<_> = issues.collect();
        issues.sort_by(|one, other| {
            let by_points = other.points.total_cmp(&one.points);
            by_points.then(other.finding.severity.cmp(&one.finding.severity))
        });
        issues
    }

    /// Its functions, the one with the most ways through it first.
    pub fn functions(&self) -> Vec<&FunctionMetrics> {
        let functions = self.metrics.iter().flat_map(|metrics| &metrics.functions);
        let mut functions: Vec<_> = functions.collect();
        functions.sort_by_key(|one| Reverse((one.ccn, one.nloc)));
        functions
    }

    /// Puts the worse one first. Those without a score are last.
    pub(in crate::analysis) fn compare(&self, other: &Self) -> Ordering {
        let score = |file: &Self| file.health().unwrap_or(f64::MAX);
        // No score is below 1, but some files would deserve it.
        let lost = |file: &Self| {
            let score = file.score.as_ref();
            score.map_or(0., |score| {
                score.structure_deduction + score.history_deduction
            })
        };
        let by_score = score(self).total_cmp(&score(other));
        by_score.then(lost(other).total_cmp(&lost(self)))
    }

    pub(in crate::analysis) fn for_numbers(&self) -> FileHealth {
        FileHealth {
            path: self.path.clone(),
            nloc: self.lines(),
            test: self.is_test,
            hotspot: self.is_hotspot(),
            score: self.score.clone(),
            fix_commits: self.changes.as_ref().map(|changes| changes.fix_commits),
        }
    }
}

impl<'a> Issue<'a> {
    /// Tells it from the others of the file.
    pub fn id(&self) -> &'a str {
        &self.finding.id
    }

    pub fn severity(&self) -> super::Severity {
        self.finding.severity
    }

    /// What kind of issue it is, for people.
    pub fn name(&self) -> String {
        name_of_kind(&self.finding.detector)
    }

    /// The function or class, or what has the issue in Terraform and others. `None` when it has no name.
    pub fn place(&self) -> Option<&'a str> {
        let finding = self.finding;
        finding.function.as_deref().or(finding.class.as_deref())
    }

    /// The first and the last line.
    pub fn lines(&self) -> (u32, u32) {
        (self.finding.start_line, self.finding.end_line)
    }

    /// Whether it is about the whole file, and not about some lines.
    pub fn is_whole_file(&self) -> bool {
        let has_lines = self.is_dangerous() || is_about(self.finding, Category::Infrastructure);
        self.place().is_none() && !has_lines
    }

    /// Whether somebody could misuse it.
    pub fn is_dangerous(&self) -> bool {
        is_about(self.finding, Category::Security)
    }

    /// Why it is one, in a sentence.
    pub fn reason(&self) -> &'a str {
        &self.finding.reason
    }

    pub fn how_to_fix(&self) -> &'static str {
        how_to_fix(&self.finding.detector)
    }

    /// Whether it names other files with the same code.
    pub(in crate::analysis) fn is_copy(&self) -> bool {
        self.finding.detector == "duplicated_code"
    }

    /// The same place with the same kind of issue. The lines can be others by now.
    pub(in crate::analysis) fn is_same(&self, other: &Issue<'_>) -> bool {
        self.finding.detector == other.finding.detector && self.place() == other.place()
    }

    /// Whether it is about how the file was changed, and not about its code.
    pub fn is_history(&self) -> bool {
        is_about(self.finding, Category::Organizational)
    }
}

fn is_about(finding: &Finding, category: Category) -> bool {
    finding.category == category
}

/// `nested_complexity` is "Nested complexity" for people, and `tf_unused_local` is "Terraform: unused local".
pub fn name_of_kind(id: &str) -> String {
    if let Some((topic, rest)) = of_infrastructure::topic(id) {
        return format!("{topic}: {}", rest.replace('_', " "));
    }
    let mut letters = id.chars();
    let first = letters.next().map(|first| first.to_ascii_uppercase());
    let name: String = first.into_iter().chain(letters).collect();
    name.replace('_', " ")
}
