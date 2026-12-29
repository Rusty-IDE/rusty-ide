//! Understands what `git status` says.

/// Asks for what [`read`] understands. The format never changes with the version or the language, and each entry ends with a
/// zero, so every file name is possible.
pub const ARGUMENTS: [&str; 5] = [
    "status",
    "--porcelain=v2",
    "--branch",
    "--untracked-files=all",
    "-z",
];

/// How a repository is.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Standing {
    pub head: Head,
    /// How many files are different from the last commit. Those with a conflict are not counted.
    pub changed: usize,
    /// How many files Git could not merge.
    pub conflicts: usize,
    /// Commits that the other side does not have.
    pub to_push: usize,
    /// Commits that only the other side has, as far as the last fetch told.
    pub to_pull: usize,
}

/// Where the repository stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Head {
    Branch(String),
    /// On no branch, but at this commit. This is its short name.
    Commit(String),
}

impl Default for Head {
    fn default() -> Self {
        Self::Branch(String::new())
    }
}

impl Head {
    /// For the user.
    pub fn label(&self) -> &str {
        let (Self::Branch(name) | Self::Commit(name)) = self;
        name
    }
}

/// Reads the answer. What it does not know is left out, because a newer Git may say more.
pub fn read(answer: &[u8]) -> Standing {
    let answer = String::from_utf8_lossy(answer);
    let mut standing = Standing::default();
    let mut commit = "";
    let mut entries = answer.split('\0');
    while let Some(entry) = entries.next() {
        let (kind, rest) = entry.split_once(' ').unwrap_or((entry, ""));
        match kind {
            "#" => match rest.split_once(' ') {
                Some(("branch.oid", name)) => commit = name,
                Some(("branch.head", "(detached)")) => {
                    let short = commit.get(..7).unwrap_or(commit);
                    standing.head = Head::Commit(short.into());
                }
                Some(("branch.head", name)) => standing.head = Head::Branch(name.into()),
                Some(("branch.ab", numbers)) => {
                    let mut numbers = numbers.split(' ').map(number);
                    standing.to_push = numbers.next().unwrap_or_default();
                    standing.to_pull = numbers.next().unwrap_or_default();
                }
                _ => {}
            },
            "1" | "?" => standing.changed += 1,
            "2" => {
                standing.changed += 1;
                // Its old name is an entry of its own.
                entries.next();
            }
            "u" => standing.conflicts += 1,
            _ => {}
        }
    }
    standing
}

/// Without its sign.
fn number(text: &str) -> usize {
    text.trim_start_matches(['+', '-'])
        .parse()
        .unwrap_or_default()
}
