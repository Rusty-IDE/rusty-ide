//! Analyses every repository that waits for it.

use std::{sync::Arc, time::Duration};

use async_trait::async_trait;

use crate::{
    processes::{Process, SignsOfLife},
    projects::Project,
    state::SharedState,
};

use super::analyser::PATIENCE;

/// How the user sees the process.
pub const ANALYSIS: &str = "Code analysis";

/// The process. It ends when none waits any more.
pub struct AnalyseCode {
    pub project: Arc<Project>,
    pub state: SharedState,
}

#[async_trait]
impl Process for AnalyseCode {
    fn name(&self) -> &'static str {
        ANALYSIS
    }

    fn patience(&self) -> Option<Duration> {
        Some(PATIENCE)
    }

    /// What does not work in one repository holds up no other.
    async fn run(&self, signs: SignsOfLife) -> Result<(), String> {
        let analyses = self.project.analyses();
        let (mut failed, mut problems) = (Vec::new(), Vec::new());
        analyses.begin();
        // The user looks at the selected one, so it goes first.
        while let Some((repository, more)) = analyses.next(self.state.now().repository.as_deref()) {
            let name = repository.file_name().unwrap_or_default().display();
            signs.tell(match more {
                0 => name.to_string(),
                _ => format!("{name}, and {more} more"),
            });
            if let Err(why) = self.project.code().look_at(&repository, &signs).await {
                problems.push(format!("{name}: {why}"));
                failed.push(repository);
            }
        }
        analyses.try_later(failed);
        signs.tell(match analyses.now().len() {
            1 => "1 repository".into(),
            all => format!("{all} repositories"),
        });
        if problems.is_empty() {
            Ok(())
        } else {
            Err(problems.join(" "))
        }
    }
}
