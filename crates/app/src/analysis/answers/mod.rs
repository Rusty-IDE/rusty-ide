//! What the agent reads about the code of the project.
//!
//! # What it does
//! The core asks through [`ProjectAnalysis`]: what is this (`context.rs`, with `folder.rs`), how far does a change reach (`radius.rs`, with `uses.rs`), how does the
//! infrastructure hang together (`infra_map.rs`, with `infra_parts.rs`), is it
//! better or worse now (`health.rs`), is all of it good enough for a goal (`reached.rs`), and before a run ends, what did it make
//! worse (`worse.rs`). `asked.rs` finds the repository of each path, `view.rs` holds what is known about one, with its
//! `graph.rs` of who uses what, and `text.rs` writes.
//!
//! # State it owns
//! None.
//!
//! # Why it is built this way
//! - Every question looks at the repository again before it is answered. The agent has often changed a file a moment ago, and
//!   the process in the background waits until it is quiet. Only what changed is read, so this takes less than a second.
//! - The answers are short text with the paths of the project, so that the agent can give them to its other tools.
//!
//! # Known weaknesses
//! - Uses from one repository to another are not seen. The answer says so.
//! - Rules about imports look at the files on the disk, so they do not see drafts.

mod asked;
mod context;
mod folder;
mod graph;
mod health;
mod infra_map;
mod infra_parts;
mod radius;
mod reached;
mod text;
mod uses;
mod view;
mod worse;

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::Arc,
};

use async_trait::async_trait;
use rusty_core::{
    analysis::{AnalysisProblem, ProjectAnalysis},
    protocol::WorkspacePath,
    tools::ChangedFile,
};

use crate::{git::Git, processes::SignsOfLife, threads::blocking};

use self::{
    asked::{by_repository, Asked},
    view::View,
    worse::Change,
};
use super::{analyser::Known, CodeAnalysis};

/// See the module. Cheap to share.
#[derive(Clone)]
pub struct Answers {
    pub code: Arc<CodeAnalysis>,
    pub git: Arc<dyn Git>,
}

#[derive(Clone, PartialEq)]
enum Question {
    Context,
    /// With names of what will be different.
    Radius(Vec<String>),
    Infrastructure,
    Health,
    /// Whether all of it has this score.
    Reached(f64),
}

/// The files as they were at the last commit, by their path. `None` for those that are new.
type Before = BTreeMap<String, Option<Vec<u8>>>;

impl Answers {
    async fn answer(&self, question: Question, paths: &[WorkspacePath]) -> String {
        let asked = self.asked(paths);
        let mut answers = asked.remarks(self.code.project());
        for (repository, paths) in asked.known {
            let answer = self.about(question.clone(), &repository, paths).await;
            answers.push(answer.unwrap_or_else(|why| {
                format!("{} could not be analysed: {why}", repository.display())
            }));
        }
        answers.join("\n\n")
    }

    /// `paths` are in the repository. An empty one is all of it.
    async fn about(
        &self,
        question: Question,
        repository: &Path,
        paths: Vec<String>,
    ) -> Result<String, String> {
        let known = self.look_at(repository).await?;
        let mut before = Before::new();
        if question == Question::Health {
            for path in paths
                .iter()
                .filter(|path| known.analysis.file(path).is_some())
            {
                let text = self.git.committed(repository, path).await?;
                before.insert(path.clone(), text);
            }
        }
        let (repository, project) = (repository.to_owned(), self.code.project().to_owned());
        blocking(move || {
            let view = View::new(&known, &repository, &project);
            Ok(match question {
                Question::Context => context::say(&view, &paths),
                Question::Radius(names) => radius::say(&view, &paths, &names),
                Question::Infrastructure => infra_map::say(&view, &paths),
                Question::Health => health::say(&view, &paths, &before),
                Question::Reached(score) => reached::say(&view, &paths, score),
            })
        })
        .await
    }

    /// What these changes made worse in one repository.
    async fn worse(
        &self,
        repository: PathBuf,
        changes: Vec<Change>,
    ) -> Result<Option<String>, String> {
        let known = self.look_at(&repository).await?;
        let project = self.code.project().to_owned();
        let say = move || {
            Ok(worse::say(
                &View::new(&known, &repository, &project),
                &changes,
            ))
        };
        blocking(say).await
    }

    async fn look_at(&self, repository: &Path) -> Result<Known, String> {
        self.code.look_at(repository, &SignsOfLife::default()).await
    }

    fn asked(&self, paths: &[WorkspacePath]) -> Asked {
        by_repository(self.code.project(), &self.code.repositories.now(), paths)
    }
}

#[async_trait]
impl ProjectAnalysis for Answers {
    async fn context(&self, paths: &[WorkspacePath]) -> Result<String, AnalysisProblem> {
        Ok(self.answer(Question::Context, paths).await)
    }

    async fn blast_radius(
        &self,
        paths: &[WorkspacePath],
        names: &[String],
    ) -> Result<String, AnalysisProblem> {
        Ok(self.answer(Question::Radius(names.to_vec()), paths).await)
    }

    async fn infrastructure(&self, paths: &[WorkspacePath]) -> Result<String, AnalysisProblem> {
        Ok(self.answer(Question::Infrastructure, paths).await)
    }

    async fn health(&self, paths: &[WorkspacePath]) -> Result<String, AnalysisProblem> {
        Ok(self.answer(Question::Health, paths).await)
    }

    async fn reached(
        &self,
        paths: &[WorkspacePath],
        score: f64,
    ) -> Result<String, AnalysisProblem> {
        Ok(self.answer(Question::Reached(score), paths).await)
    }

    async fn made_worse(&self, changed: &[ChangedFile]) -> Result<Option<String>, AnalysisProblem> {
        let mut changes = BTreeMap::<PathBuf, Vec<Change>>::new();
        for file in changed {
            // One that is in no repository is not analysed, and one that was deleted is not worse.
            let place = self.asked(std::slice::from_ref(&file.path)).of_file();
            if let (Some((repository, path)), Some(after)) = (place, file.after.clone()) {
                let before = file.before.clone();
                let change = Change {
                    path,
                    before,
                    after,
                };
                changes.entry(repository).or_default().push(change);
            }
        }
        let mut answers = Vec::new();
        for (repository, changes) in changes {
            let worse = self.worse(repository, changes).await;
            answers.extend(worse.map_err(AnalysisProblem)?);
        }
        Ok((!answers.is_empty()).then(|| answers.join("\n\n")))
    }
}
