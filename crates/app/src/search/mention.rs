//! Files that a message names, such as `@src/main.rs`. The agent gets the path, and reads what it needs of the file.

use std::ops::Range;

/// What the user types after an `@`, so that they can pick a file or folder for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mention {
    /// From the `@` to the cursor, in bytes.
    pub place: Range<usize>,
    /// What is after the `@`.
    pub typed: String,
}

/// The one that ends at the cursor. An `@` inside a word, such as in an address for mail, is none.
pub fn mention(text: &str, cursor: usize) -> Option<Mention> {
    let before = text.get(..cursor)?;
    let start = before.rfind('@')?;
    let typed = &before[start + 1..];
    let is_typed = begins(&before[..start]) && !typed.contains([' ', '\n', '\t', '"']);
    is_typed.then(|| Mention {
        place: start..cursor,
        typed: typed.into(),
    })
}

impl Mention {
    /// What to write in its place for this path.
    pub fn written(path: &str) -> String {
        if path.contains(' ') {
            format!("@\"{path}\" ")
        } else {
            format!("@{path} ")
        }
    }
}

/// Whether a message names a file or folder.
pub fn has_mention(text: &str) -> bool {
    let mut places = text.match_indices('@');
    places.any(|(place, _)| {
        let is_followed = text[place + 1..].starts_with(|next: char| !next.is_whitespace());
        begins(&text[..place]) && is_followed
    })
}

/// Whether an `@` after this text can begin one.
fn begins(before: &str) -> bool {
    let last = before.chars().last();
    last.is_none_or(|last| last.is_whitespace() || matches!(last, '(' | '[' | '"' | '\''))
}
