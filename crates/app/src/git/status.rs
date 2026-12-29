//! Understands what `git status` says.

use std::sync::Arc;

use super::Unfinished;

/// Asks for what [`read`] understands. The format never changes with the version or the language, and each entry ends with a
/// zero, so every file name is possible. What is changed inside of a submodule is shown there.
pub const ARGUMENTS: [&str; 6] = [
    "status",
    "--porcelain=v2",
    "--branch",
    "--untracked-files=all",
    "--ignore-submodules=dirty",
    "-z",
];

/// How a repository is.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Standing {
    pub head: Head,
    /// What is in the lists, one list after the other. A file that was changed again after it was staged is in two of them.
    pub files: Arc<Vec<ListedFile>>,
    /// How many files are different from the last commit. Those with a conflict are not counted.
    pub changed: usize,
    /// How many files Git could not merge.
    pub conflicts: usize,
    /// The branch tracked by the current branch, when one is configured.
    pub upstream: Option<String>,
    /// Whether Git reported valid ahead and behind counts for the upstream.
    pub ahead_behind_known: bool,
    /// Commits that the upstream does not have, when the counts are known.
    pub to_push: usize,
    /// Commits that only the other side has, as far as the last fetch told.
    pub to_pull: usize,
    /// What waits to be finished. The folder of Git says so, and not its status.
    pub unfinished: Option<Unfinished>,
}

impl Standing {
    /// Something else can be begun. The error is for the user.
    pub(super) fn is_free(&self) -> Result<(), String> {
        if self.unfinished.is_some() || self.conflicts > 0 {
            return Err("Solve the conflicts and finish what is going on first.".into());
        }
        Ok(())
    }
}

/// Where the repository stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Head {
    Branch(String),
    /// On no branch, but at this commit. This is its short name.
    Commit(String),
}

/// A file that is different.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ListedFile {
    pub list: List,
    /// From the folder of the repository.
    pub path: String,
    /// Where it was before, when it was moved.
    pub before: Option<String>,
    pub change: Change,
}

/// Where a file is listed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum List {
    /// Git could not merge it.
    Conflicts,
    /// Is part of the next commit.
    Staged,
    /// Is not.
    Changed,
    /// Git does not know it yet.
    New,
}

/// What happened to a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Change {
    Added,
    Edited,
    Deleted,
    Moved,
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

impl ListedFile {
    /// All names that Git needs to find it. In them a star is only a star.
    pub(super) fn names(&self) -> impl Iterator<Item = String> + use<'_> {
        let names = [Some(&self.path), self.before.as_ref()];
        let names = names.into_iter().flatten();
        names.map(|name| format!(":(literal){name}"))
    }
}

/// Reads the answer. What it does not know is left out, because a newer Git may say more.
pub fn read(answer: &[u8]) -> Standing {
    let answer = String::from_utf8_lossy(answer);
    let mut standing = Standing::default();
    let (mut files, mut commit) = (Vec::new(), "");
    let mut entries = answer.split('\0');
    while let Some(entry) = entries.next() {
        let (kind, rest) = entry.split_once(' ').unwrap_or((entry, ""));
        match kind {
            "#" => read_head(rest, &mut commit, &mut standing),
            "1" => {
                standing.changed += 1;
                files.extend(known(rest, 7, None));
            }
            "2" => {
                standing.changed += 1;
                // Its old name is an entry of its own.
                files.extend(known(rest, 8, entries.next()));
            }
            "u" => {
                standing.conflicts += 1;
                let path = rest.splitn(10, ' ').last().unwrap_or_default();
                files.push(listed(List::Conflicts, path, Change::Edited));
            }
            // A folder is a repository of its own that is inside of this one. It is no file to commit or to throw away.
            "?" if !rest.ends_with('/') => {
                standing.changed += 1;
                files.push(listed(List::New, rest, Change::Added));
            }
            _ => {}
        }
    }
    files.sort_unstable();
    standing.files = Arc::new(files);
    standing
}

fn read_head<'a>(line: &'a str, commit: &mut &'a str, standing: &mut Standing) {
    match line.split_once(' ') {
        Some(("branch.oid", name)) => *commit = name,
        Some(("branch.head", "(detached)")) => {
            let short = commit.get(..7).unwrap_or(commit);
            standing.head = Head::Commit(short.into());
        }
        Some(("branch.head", name)) => standing.head = Head::Branch(name.into()),
        Some(("branch.upstream", name)) => standing.upstream = Some(name.into()),
        Some(("branch.ab", numbers)) => {
            let mut numbers = numbers.split_whitespace();
            let ahead = numbers.next().and_then(|n| n.strip_prefix('+'));
            let behind = numbers.next().and_then(|n| n.strip_prefix('-'));
            if let (Some(ahead), Some(behind), None) = (ahead, behind, numbers.next()) {
                if let (Ok(ahead), Ok(behind)) = (ahead.parse(), behind.parse()) {
                    standing.to_push = ahead;
                    standing.to_pull = behind;
                    standing.ahead_behind_known = true;
                }
            }
        }
        _ => {}
    }
}

/// A file that Git knows, in each list where it belongs. Its name is after so many other `parts`.
fn known(entry: &str, parts: usize, before: Option<&str>) -> Vec<ListedFile> {
    let path = entry.splitn(parts + 1, ' ').last().unwrap_or_default();
    let mut letters = entry.chars();
    let lists = [List::Staged, List::Changed].into_iter();
    let files = lists.filter_map(|list| {
        let change = match letters.next()? {
            '.' => return None,
            'A' | 'C' => Change::Added,
            'D' => Change::Deleted,
            'R' => Change::Moved,
            _ => Change::Edited,
        };
        let mut file = listed(list, path, change);
        if change == Change::Moved {
            file.before = before.map(Into::into);
        }
        Some(file)
    });
    files.collect()
}

fn listed(list: List, path: &str, change: Change) -> ListedFile {
    ListedFile {
        list,
        path: path.into(),
        before: None,
        change,
    }
}
