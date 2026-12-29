//! Finds what can be opened: addresses, and places in files such as `src/main.rs:12`.

use std::path::{Path, PathBuf};

use alacritty_terminal::{grid::Dimensions, index::Column, term::cell::Flags};

use super::{Cell, Terminal};

/// Something in a terminal that can be opened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Link {
    Web(String),
    File {
        path: PathBuf,
        /// Counted from 1.
        line: Option<u32>,
    },
}

impl Terminal {
    /// What is here, if it can be opened. It looks on the disk whether there is such a file.
    ///
    /// The terminal does not know where the user went with `cd`, so files are searched from the folder where it was started.
    pub fn link(&self, cell: Cell) -> Option<Link> {
        let term = self.term.lock();
        let point = cell.point(term.grid().display_offset());
        if point.column >= term.columns() || point.line > term.bottommost_line() {
            return None;
        }
        // Programs can say themselves that something is a link.
        if let Some(link) = term.grid()[point].hyperlink() {
            return web(link.uri());
        }
        // A long line goes on in the next one.
        let (mut at, last) = (term.line_search_left(point), term.line_search_right(point));
        let (mut text, mut clicked) = (String::new(), 0);
        while at <= last {
            if at == point {
                clicked = text.len();
            }
            let here = &term.grid()[at];
            if !here.flags.contains(Flags::WIDE_CHAR_SPACER) {
                text.push(here.c);
            }
            at.column += 1;
            if at.column > term.last_column() {
                at.line += 1;
                at.column = Column(0);
            }
        }
        drop(term);
        let word = word(&text, clicked)?;
        web(word).or_else(|| file(word, &self.folder))
    }
}

/// What is around this place, without what is only around it in a sentence.
fn word(text: &str, place: usize) -> Option<&str> {
    let is_end = |letter: char| letter.is_whitespace() || "\"'`<>()[]{}|,".contains(letter);
    let (before, behind) = text.split_at_checked(place)?;
    let start = before.rfind(is_end).map_or(0, |end| {
        end + before[end..].chars().next().map_or(1, char::len_utf8)
    });
    let end = place + behind.find(is_end).unwrap_or(behind.len());
    let word = text[start..end].trim_end_matches(['.', ':', ';', '!', '?']);
    (!word.is_empty()).then_some(word)
}

/// Only addresses that a browser opens. Others could start any app.
fn web(word: &str) -> Option<Link> {
    let is_web = word.starts_with("https://") || word.starts_with("http://");
    is_web.then(|| Link::Web(word.into()))
}

/// Such as `src/main.rs`, `src/main.rs:12` or `src/main.rs:12:5`.
fn file(word: &str, folder: &Path) -> Option<Link> {
    let mut parts = word.split(':');
    let path = folder.join(parts.next().filter(|name| !name.is_empty())?);
    let line = parts.next().and_then(|line| line.parse().ok());
    path.is_file().then_some(Link::File { path, line })
}
