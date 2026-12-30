//! A line that was found, so that a narrow list can show it.

use std::ops::Range;

use regex::Regex;

/// How much is shown before the first find, in characters.
const LEAD: usize = 14;

/// See the module.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    /// Counted from 1.
    pub number: u32,
    /// Without the spaces at the start, and without the start when the find is far behind it.
    pub text: String,
    /// Where the finds are in it, in bytes.
    pub finds: Vec<Range<usize>>,
}

impl Line {
    pub(super) fn new(number: u32, line: &str, matcher: &Regex) -> Self {
        let first = matcher.find(line).map_or(0, |find| find.start());
        let indent = line.len() - line.trim_start().len();
        let before = line[..first].char_indices().rev().nth(LEAD);
        let cut = before.map(|(place, _)| place).filter(|cut| *cut > indent);
        // The find can be in the spaces themselves.
        let start = cut.unwrap_or(indent).min(first);
        let mark = if cut.is_some() { "…" } else { "" };
        let finds = matcher.find_iter(line).filter(|find| !find.is_empty());
        let moved = |place: usize| place - start + mark.len();
        Self {
            number,
            text: format!("{mark}{}", &line[start..]),
            finds: finds
                .map(|find| moved(find.start())..moved(find.end()))
                .collect(),
        }
    }
}
