//! The rules of a project for its code, from `.rusty/guidelines`. The user writes them, or lets the skill `guidelines` do it.

use std::{
    cmp::Reverse,
    fs,
    path::{Path, PathBuf},
};

use rusty_code_analysis::metrics::FileMetrics;
use rusty_code_health::DetectorConfig;
use rusty_guidelines::{
    check_file, FileInput, Guidelines, Import, Kinds, RuleKind, Violation, GUIDELINES_DIR,
    RULES_FILE, STYLE_FILE,
};

/// See the module.
pub struct Rules {
    guidelines: Guidelines,
    /// Why they cannot be used, for the user.
    pub problem: Option<String>,
    repository: PathBuf,
    /// The folder they are for. Their paths begin there.
    folder: PathBuf,
}

impl Rules {
    /// Those of the repository, or of the project when it has none. Whichever folder is inside of the other goes first.
    pub fn read(repository: &Path, project: &Path) -> Self {
        let mut folders = [repository, project];
        folders.sort_by_key(|folder| Reverse(folder.as_os_str().len()));
        let has_rules = |folder: &&Path| folder.join(GUIDELINES_DIR).is_dir();
        let folder = folders.into_iter().find(has_rules).unwrap_or(repository);
        let read = |name| fs::read_to_string(folder.join(GUIDELINES_DIR).join(name)).ok();
        let (rules, style) = (read(RULES_FILE), read(STYLE_FILE));
        let (guidelines, problem) = match Guidelines::parse(rules.as_deref(), style.as_deref()) {
            Ok(guidelines) => (guidelines, None),
            Err(why) => {
                let why: Vec<_> = why.iter().map(ToString::to_string).collect();
                (Guidelines::empty(), Some(why.join("; ")))
            }
        };
        Self {
            guidelines,
            problem,
            repository: repository.into(),
            folder: folder.into(),
        }
    }

    /// From when on something in the code lowers its score.
    pub fn limits(&self) -> DetectorConfig {
        self.guidelines.detectors()
    }

    /// Where this text breaks them. `imports` are the files it uses, with the line where it does.
    pub fn broken(
        &self,
        path: &str,
        source: &str,
        metrics: Option<&FileMetrics>,
        imports: &[(&str, u32)],
    ) -> Vec<Violation> {
        let Some(path) = self.path(path) else {
            return Vec::new();
        };
        let import = |(target, line): &(&str, u32)| {
            let target = self.path(target)?;
            Some(Import {
                target,
                line: *line,
            })
        };
        let imports: Vec<_> = imports.iter().filter_map(import).collect();
        let file = FileInput {
            path: &path,
            source,
            metrics,
            imports: Some(&imports),
        };
        check_file(&self.guidelines, &file, Kinds::ALL)
    }

    /// Those for a file that only a reader can check.
    pub fn in_words(&self, path: &str) -> Vec<&str> {
        let path = self.path(path);
        let rules = path.map(|path| self.guidelines.rules_for(&path));
        let words = rules
            .into_iter()
            .flatten()
            .filter_map(|rule| match &rule.kind {
                RuleKind::Prose { text } => Some(&**text),
                _ => None,
            });
        words.collect()
    }

    /// The file about how the code should look, when it says something about this path.
    pub fn style(&self, path: &str) -> Option<PathBuf> {
        let is_about = !self
            .guidelines
            .style()
            .for_path(&self.path(path)?)
            .is_empty();
        is_about.then(|| self.folder.join(GUIDELINES_DIR).join(STYLE_FILE))
    }

    /// A path of the repository, as the rules write it. `None` when they are not for it.
    fn path(&self, path: &str) -> Option<String> {
        let path = self.repository.join(path);
        let path = path.strip_prefix(&self.folder).ok()?;
        Some(path.to_string_lossy().replace('\\', "/"))
    }
}
