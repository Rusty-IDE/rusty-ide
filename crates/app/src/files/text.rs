//! The text of a file, as the user edits it.

use std::ops::Range;

use similar::{capture_diff_slices, Algorithm, DiffOp};

/// How the lines of a file end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineEnds {
    /// As they are in the text. Some files mix them.
    AsWritten,
    /// All as on Windows. The user edits the text without them, so that new lines get the same.
    Windows,
}

/// The text to edit, and what [`written`] needs to make the same file of it.
pub fn edited(file: String) -> (String, LineEnds) {
    let lines = file.matches('\n').count();
    if lines == 0 || lines != file.matches("\r\n").count() {
        return (file, LineEnds::AsWritten);
    }
    (file.replace("\r\n", "\n"), LineEnds::Windows)
}

/// What to write into the file.
pub fn written(text: &str, ends: LineEnds) -> String {
    match ends {
        LineEnds::AsWritten => text.into(),
        LineEnds::Windows => text.replace('\n', "\r\n"),
    }
}

/// More text than this is not compared letter by letter, because that takes long.
const MOST_LETTERS: usize = 4000;

/// What to replace in a text to make another one of it, in as small parts as possible. So a cursor stays where it is when
/// something else changes.
pub fn edits<'a>(from: &str, to: &'a str) -> Vec<Edit<'a>> {
    let by_lines = differences(from, to, lines(from), lines(to));
    let edits = by_lines.into_iter().flat_map(|(range, new)| {
        let old = &from[range.clone()];
        if old.len().max(new.len()) > MOST_LETTERS {
            return vec![(range, new)];
        }
        let inside = differences(old, new, letters(old), letters(new)).into_iter();
        let shifted = |edit: Range<usize>| edit.start + range.start..edit.end + range.start;
        inside.map(|(edit, new)| (shifted(edit), new)).collect()
    });
    edits.collect()
}

/// A part of a text, and what comes in its place.
pub type Edit<'a> = (Range<usize>, &'a str);

type Parts = Vec<Range<usize>>;

fn lines(text: &str) -> Parts {
    let mut end = 0;
    let lines = text.split_inclusive('\n').map(|line| {
        let start = end;
        end += line.len();
        start..end
    });
    lines.collect()
}

fn letters(text: &str) -> Parts {
    let letters = text.char_indices();
    letters
        .map(|(start, letter)| start..start + letter.len_utf8())
        .collect()
}

/// Compares two texts by these parts of them.
fn differences<'a>(from: &str, to: &'a str, old: Parts, new: Parts) -> Vec<Edit<'a>> {
    let before: Vec<_> = old.iter().map(|part| &from[part.clone()]).collect();
    let after: Vec<_> = new.iter().map(|part| &to[part.clone()]).collect();
    let ops = capture_diff_slices(Algorithm::Myers, &before, &after);
    let changed = ops.iter().filter(|op| !matches!(op, DiffOp::Equal { .. }));
    let edits = changed.map(|op| {
        let new = place(&new, op.new_range(), to.len());
        (place(&old, op.old_range(), from.len()), &to[new])
    });
    edits.collect()
}

/// Where a place in the text is after these edits.
pub fn moved(place: usize, edits: &[Edit<'_>]) -> usize {
    let (mut before, mut after) = (0, 0);
    for (range, new) in edits.iter().filter(|(range, _)| range.start <= place) {
        if place < range.end {
            // In a line that changed: as far in as before, if it is that long.
            let inside = new.floor_char_boundary(place - range.start);
            return range.start + after - before + inside;
        }
        before += range.len();
        after += new.len();
    }
    place + after - before
}

/// Where these parts are in the text.
fn place(parts: &[Range<usize>], wanted: Range<usize>, end: usize) -> Range<usize> {
    let start_of = |part: usize| parts.get(part).map_or(end, |part| part.start);
    start_of(wanted.start)..start_of(wanted.end)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_of_windows_stay_and_mixed_ones_are_left_alone() {
        for (file, text) in [("a\r\nb\r\n", "a\nb\n"), ("a\r\nb\n", "a\r\nb\n")] {
            let (edited, ends) = edited(file.into());
            assert_eq!(edited, text);
            assert_eq!(written(&edited, ends), file);
        }
    }

    #[test]
    fn only_what_changed_is_replaced() {
        let (from, to) = ("one\ntwo\nthrée\nfour", "zero\none\ntwo\nthrée\n4");
        let edits = edits(from, to);
        assert_eq!(edits, [(0..0, "zero\n"), (15..19, "4")]);
        let places = [0, 5, 17, 19].map(|place| moved(place, &edits));
        assert_eq!(places, [5, 10, 21, 21]);
    }

    #[test]
    fn a_cursor_stays_at_its_letters_when_its_line_changes() {
        let (from, to) = ("helloline\n", "by git\n    hello line\n");
        let edits = edits(from, to);
        assert_eq!(moved(5, &edits), to.find("hello").unwrap() + 6);
        let mut made = from.to_owned();
        for (range, new) in edits.into_iter().rev() {
            made.replace_range(range, new);
        }
        assert_eq!(made, to);
    }
}
