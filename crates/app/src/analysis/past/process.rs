//! Gives scores to the commits of a repository.

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use async_trait::async_trait;
use rusty_code_analysis::metrics::METRICS_VERSION;
use rusty_code_health::DetectorConfig;

use crate::{
    analysis::{analyser::PATIENCE, keep::Kept, rules::Rules},
    git::Moment,
    processes::{Process, SignsOfLife},
    projects::Project,
    threads::blocking,
};

use super::{
    choose::choose,
    score::{together, Known, Scorer},
    Past, PastScore, Scores,
};

/// How the user sees the process.
pub const PAST: &str = "Code of the past";

/// Is raised when [`Past`] is written differently, or its scores are made differently.
const FORMAT: u32 = 1;

/// The process. What has a score already gets no new one, so the next time is short.
pub struct ScorePast {
    pub project: Arc<Project>,
    pub repository: PathBuf,
}

#[async_trait]
impl Process for ScorePast {
    fn name(&self) -> &'static str {
        PAST
    }

    fn patience(&self) -> Option<Duration> {
        Some(PATIENCE)
    }

    async fn run(&self, signs: SignsOfLife) -> Result<(), String> {
        let code = self.project.code();
        let (repository, project) = (self.repository.clone(), self.project.folder().to_owned());
        let limits = blocking(move || Ok(Rules::read(&repository, &project).limits())).await?;
        let made_with = format!("{FORMAT} {METRICS_VERSION} {}", limits.digest());
        let last = self.last(code.kept_past(), &made_with).await;
        let chosen = choose(self.project.git().moments(&self.repository).await?);
        let known = last.commits.iter().cloned();
        let mut work = Work {
            now: self.now(limits.clone()).await?,
            scores: known.map(|one| (one.commit.clone(), one)).collect(),
            made_with,
            chosen,
        };
        self.tell(&work);
        if self.score(&mut work, limits.clone(), &signs).await? == 0 {
            return Ok(());
        }
        // Somebody may have worked on the code meanwhile.
        work.now = self.now(limits).await?;
        self.tell(&work);
        self.keep(code.kept_past()).await
    }
}

/// How far it is.
struct Work {
    made_with: String,
    chosen: Vec<Moment>,
    /// By the commit.
    scores: BTreeMap<String, Arc<PastScore>>,
    now: Arc<Scores>,
}

impl ScorePast {
    /// Gives a score to each commit that has none, and tells how many those were.
    async fn score(
        &self,
        work: &mut Work,
        limits: DetectorConfig,
        signs: &SignsOfLife,
    ) -> Result<usize, String> {
        let scorer = Scorer {
            git: &**self.project.git(),
            repository: &self.repository,
            limits,
        };
        let is_new = |one: &&Moment| !work.scores.contains_key(&one.commit);
        // The user looks at the last ones first.
        let new: Vec<_> = work.chosen.iter().rev().filter(is_new).cloned().collect();
        let mut known = Known::new();
        for (done, moment) in new.iter().enumerate() {
            signs.tell(format!("{done} of {} commits", new.len()));
            let score = scorer.score(moment.clone(), &mut known).await?;
            work.scores.insert(moment.commit.clone(), Arc::new(score));
            self.tell(work);
        }
        signs.tell(format!("{} commits", work.chosen.len()));
        Ok(new.len())
    }

    /// The scores of the files on the disk, as the last analysis measured them.
    async fn now(&self, limits: DetectorConfig) -> Result<Arc<Scores>, String> {
        let analysis = self.project.analyses().of(&self.repository);
        let analysis = analysis.unwrap_or_default();
        blocking(move || {
            let files = analysis.files.iter();
            let files = files
                .filter_map(|file| Some((&*file.path, file.metrics.as_deref()?, file.is_test)));
            Ok(Arc::new(together(files, &limits)))
        })
        .await
    }

    /// What is known already, if it can still be compared.
    async fn last(&self, kept: Option<Kept>, made_with: &str) -> Arc<Past> {
        let last = match (self.project.pasts().of(&self.repository), kept) {
            (Some(last), _) => Some(last),
            (None, Some(kept)) => {
                let repository = self.repository.clone();
                let read = blocking(move || Ok(kept.read::<Past>(&repository))).await;
                read.ok().flatten().map(Arc::new)
            }
            (None, None) => None,
        };
        let last = last.filter(|last| last.made_with == made_with);
        last.unwrap_or_default()
    }

    /// Shows the commits that have a score.
    fn tell(&self, work: &Work) {
        let commits = work.chosen.iter();
        let commits = commits.filter_map(|one| work.scores.get(&one.commit));
        let past = Past {
            made_with: work.made_with.clone(),
            commits: commits.cloned().collect(),
            now: work.now.clone(),
        };
        self.project.pasts().tell(&self.repository, Arc::new(past));
    }

    async fn keep(&self, kept: Option<Kept>) -> Result<(), String> {
        let Some((kept, past)) = kept.zip(self.project.pasts().of(&self.repository)) else {
            return Ok(());
        };
        let repository: &Path = &self.repository;
        let repository = repository.to_owned();
        blocking(move || kept.write(&repository, &*past)).await
    }
}
