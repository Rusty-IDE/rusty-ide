//! The lines between two `---` at the top of `change.md`, such as `status: building`.

/// How far a change is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Draft,
    Specified,
    Planned,
    Building,
    Verifying,
    Done,
    Archived,
}

impl Status {
    const ALL: [Self; 7] = [
        Self::Draft,
        Self::Specified,
        Self::Planned,
        Self::Building,
        Self::Verifying,
        Self::Done,
        Self::Archived,
    ];

    /// For the user. In the file it has small letters.
    pub fn label(self) -> &'static str {
        match self {
            Self::Draft => "Draft",
            Self::Specified => "Specified",
            Self::Planned => "Planned",
            Self::Building => "Building",
            Self::Verifying => "Verifying",
            Self::Done => "Done",
            Self::Archived => "Archived",
        }
    }

    /// An unknown word counts as a draft, because people write these files too.
    pub(super) fn of(text: &str) -> Self {
        let word = value(text, "status").unwrap_or_default();
        let mut all = Self::ALL.into_iter();
        let known = all.find(|status| status.label().eq_ignore_ascii_case(&word));
        known.unwrap_or(Self::Draft)
    }
}

/// What a line of the head says. `None` when it says nothing.
pub fn value(text: &str, name: &str) -> Option<String> {
    let (head, _) = split(text)?;
    let mut lines = head.lines().filter_map(|line| line.split_once(':'));
    let (_, value) = lines.find(|(found, _)| found.trim() == name)?;
    let value = value.trim().trim_matches(['"', '\'']);
    (!value.is_empty()).then(|| value.to_owned())
}

/// The text below the head.
pub fn without(text: &str) -> &str {
    split(text).map_or(text, |(_, rest)| rest)
}

fn split(text: &str) -> Option<(&str, &str)> {
    let text = text.strip_prefix("---")?.trim_start_matches('\r');
    let (head, rest) = text.strip_prefix('\n')?.split_once("\n---")?;
    Some((head, rest.trim_start()))
}
