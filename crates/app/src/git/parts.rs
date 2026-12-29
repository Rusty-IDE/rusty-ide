//! The parts of a text that two sides have changed, and how they become one text again.

/// How long the marks of Git are here. No text has this by itself.
pub(super) const MARK: usize = 37;

/// Some lines of a file. Each ends with a line end, except perhaps the last one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Part {
    /// Both sides have it, or only one of them has changed it.
    Fits(String),
    /// Both sides have changed it, and not in the same way.
    Differs { yours: String, theirs: String },
}

/// Takes a merged text apart at the marks.
pub(super) fn read(merged: &str) -> Vec<Part> {
    let is_mark = |line: &str, letter: char| {
        let rest = line.trim_start_matches(letter);
        line.len() - rest.len() == MARK && rest.starts_with([' ', '\n'])
    };
    let mut parts = Vec::new();
    let (mut fits, mut yours, mut theirs) = (String::new(), None::<String>, None::<String>);
    for line in merged.split_inclusive('\n') {
        if is_mark(line, '<') {
            yours = Some(String::new());
        } else if is_mark(line, '=') && yours.is_some() {
            theirs = Some(String::new());
        } else if is_mark(line, '>') && theirs.is_some() {
            if !fits.is_empty() {
                parts.push(Part::Fits(std::mem::take(&mut fits)));
            }
            parts.push(Part::Differs {
                yours: yours.take().unwrap_or_default(),
                theirs: theirs.take().unwrap_or_default(),
            });
        } else {
            let open = theirs.as_mut().or(yours.as_mut());
            open.unwrap_or(&mut fits).push_str(line);
        }
    }
    if !fits.is_empty() {
        parts.push(Part::Fits(fits));
    }
    parts
}

/// One text of several. A line that goes on in the next one gets its end.
pub fn joined<'a>(texts: impl IntoIterator<Item = &'a str>) -> String {
    let mut all = String::new();
    for text in texts.into_iter().filter(|text| !text.is_empty()) {
        if !all.is_empty() && !all.ends_with('\n') {
            all.push('\n');
        }
        all.push_str(text);
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_of_the_text_itself_are_no_marks() {
        let short = "<<<<<<< a\n=======\n>>>>>>> b\n";
        assert_eq!(read(short), [Part::Fits(short.into())]);
    }

    #[test]
    fn only_a_line_that_goes_on_gets_an_end() {
        assert_eq!(joined(["a", "", "b\n", "c"]), "a\nb\nc");
        assert_eq!(joined(["a", ""]), "a");
    }
}
