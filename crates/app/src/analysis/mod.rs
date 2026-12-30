//! How good the code of a project is.
//!
//! # What it does
//! Every repository of the project is analysed: each file gets a score from 1 to 10, and the reasons for it. `analyser.rs` does
//! that for one repository. It reads the files with their imports (`languages.rs`) and the history in Git, measures each file
//! (`measure.rs`), sees who uses it and which tests it has (`connections.rs`), and gives the scores (`judge.rs`). Files such as Terraform and
//! pipelines are judged by rules of their own (`infrastructure.rs`). The project can have limits
//! and rules of its own (`rules.rs`).
//!
//! `follow.rs` notices when an analysis is needed, and `process.rs` does what waits, one repository after the other.
//!
//! `code.rs` lets both the process and the agent use the same analysis. `health/` says what the result means for the user, and
//! `answers/` what it means for the agent. `past/` does the same for commits of the past, when the user wants to see it.
//!
//! # State it owns
//! None. [`Analyses`] belong to the project, and `keep.rs` has the last one of each repository on the disk.
//!
//! # Why it is built this way
//! - The core has the parts that read, measure and score, because its tools for the agent will need the same. The app decides
//!   when, and puts them together.
//! - No model is asked. The same code always gets the same score.
//! - The whole analysis is kept, and not only the measurements. So the next start shows it at once, and then measures only the
//!   files that are different.
//!
//! # Known weaknesses
//! - A folder that is in no repository is not analysed.
//! - Worktrees are not analysed, unless one is opened as the project. They hold nearly the same code as their repository.
//! - Who uses a file comes from imports. What finds together only while the program runs is not seen.
//! - The parts of the core that read files do not work on Windows yet.
//! - The analysis of a repository that is gone stays on the disk.

mod analyser;
mod analyses;
mod answers;
mod code;
mod connections;
mod follow;
mod health;
mod infrastructure;
mod judge;
mod keep;
mod languages;
mod measure;
mod past;
mod process;
mod rules;
#[cfg(test)]
mod tests;

use std::sync::Arc;

use rusty_code_analysis::metrics::{FileMetrics, METRICS_VERSION};
use rusty_code_health::{FileScore, Finding};
use rusty_git_analysis::FileSignals;
use serde::{Deserialize, Serialize};

pub use self::{
    analyses::{Analyses, Done},
    answers::Answers,
    code::CodeAnalysis,
    follow::FollowCode,
    health::{
        ask_to_fix, map, name_of_kind, skill_to_fix, Band, Filter, FolderHealth, Health, Issue,
        Kind, Place, Severity, Tile, What,
    },
    infrastructure::RunsOn,
    past::{FileMove, Past, PastScore, Pasts, ScorePast, Scores, PAST},
    process::{AnalyseCode, ANALYSIS},
};

/// Is raised when [`Analysis`] is written differently.
const FORMAT: u32 = 3;

/// What is known about the code of one repository.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Analysis {
    /// How it is written and measured. Others are not understood.
    version: (u32, u32),
    /// By their path.
    pub files: Vec<AnalysedFile>,
    /// Why nothing is known about how the files were changed. Scores are better without that than with it.
    pub without_history: Option<String>,
    /// Why the rules of the project could not be read.
    pub without_rules: Option<String>,
}

/// A file of code, or of infrastructure.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnalysedFile {
    /// From the folder of the repository.
    pub path: String,
    /// Is different when the content is.
    content: String,
    pub is_test: bool,
    /// How many files import it.
    pub users: u32,
    /// The numbers of its functions and classes. `None` when it could not be measured.
    pub metrics: Option<Arc<FileMetrics>>,
    /// `None` for code.
    pub runs_on: Option<RunsOn>,
    /// How it was changed in the past.
    pub changes: Option<FileSignals>,
    /// What lowers its score.
    pub findings: Vec<Finding>,
    pub score: Option<FileScore>,
}

impl Default for Analysis {
    /// Knows nothing.
    fn default() -> Self {
        Self {
            version: (FORMAT, METRICS_VERSION),
            files: Vec::new(),
            without_history: None,
            without_rules: None,
        }
    }
}

impl Analysis {
    /// The file with this path.
    pub fn file(&self, path: &str) -> Option<&AnalysedFile> {
        let place = self.files.binary_search_by(|file| (*file.path).cmp(path));
        self.files.get(place.ok()?)
    }

    fn is_understood(&self) -> bool {
        self.version == Self::default().version
    }
}
