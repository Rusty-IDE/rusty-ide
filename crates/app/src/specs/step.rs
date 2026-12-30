//! What the agent does next with a change. Each step is a message to it, which the user can change before it is sent.

use super::{read::Kind, Entry, Status};

/// See the module.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Write,
    Design,
    Build,
    Archive,
}

impl Step {
    pub const ALL: [Self; 4] = [Self::Write, Self::Design, Self::Build, Self::Archive];
    /// The skill of the agent that knows how to do them.
    pub const SKILL: &str = "spec";

    /// What the button says.
    pub fn label(self) -> &'static str {
        match self {
            Self::Write => "Write the spec",
            Self::Design => "Design and tasks",
            Self::Build => "Build",
            Self::Archive => "Archive",
        }
    }

    pub fn about(self) -> &'static str {
        match self {
            Self::Write => "The agent looks at the project, asks you what is open, and writes what the change must do",
            Self::Design => "The agent works out how to build it, in small tasks",
            Self::Build => "The agent works through the tasks until a reviewer agrees that the spec is met",
            Self::Archive => "The agent puts the requirements into the capabilities, and the change into the archive",
        }
    }

    /// What usually comes next. `None` when it is no change, or when it is over.
    pub fn next(entry: &Entry) -> Option<Self> {
        let Kind::Change(change) = &entry.kind else {
            return None;
        };
        match change.status {
            Status::Draft => Some(Self::Write),
            Status::Specified => Some(Self::Design),
            Status::Planned | Status::Building | Status::Verifying => Some(Self::Build),
            Status::Done => Some(Self::Archive),
            Status::Archived => None,
        }
    }

    /// What has to be there before, for the user.
    pub fn why_not(self, entry: &Entry) -> Option<&'static str> {
        let has_tasks = entry.change().is_some_and(|change| change.tasks > 0);
        match self {
            Self::Design if !entry.has("spec") => Some("Write the spec first"),
            Self::Build if !has_tasks => Some("Write the design and the tasks first"),
            Self::Archive if !entry.has("spec") => Some("There is no spec to archive"),
            Self::Write | Self::Design | Self::Build | Self::Archive => None,
        }
    }

    /// What the agent is told. The folder is that of the change, as seen from the project.
    pub fn message(self, folder: &str) -> String {
        match self {
            Self::Write => format!("Write the spec of the change in {folder}."),
            Self::Design => format!("Write the design and the tasks of the change in {folder}."),
            Self::Build => format!(
                "/goal The change in {folder} is built: every task in its tasks.md is done and ticked, its verification.md shows \
                 for every criterion of its spec.md that it is met, and the checks of the project pass. What only a person can \
                 try is listed there, and does not count."
            ),
            Self::Archive => format!(
                "Archive the change in {folder}: put its requirements into the capabilities, and move it into the archive."
            ),
        }
    }
}
