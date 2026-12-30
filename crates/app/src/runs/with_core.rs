//! Reads the runs from the core.

use async_trait::async_trait;
use jiff::ZonedDateTime;
use rusty_core::{
    front_door::Core,
    protocol::{ConversationId, RunId, Sequence, Timestamp},
};

use crate::Threads;

use super::{
    timeline::{Steps, Timeline},
    Listed, Run, Runs, Step,
};

/// See the module.
pub struct CoreRuns {
    core: Core,
    threads: Threads,
}

impl CoreRuns {
    pub fn new(core: Core, threads: Threads) -> Self {
        Self { core, threads }
    }
}

#[async_trait]
impl Runs for CoreRuns {
    async fn list(&self) -> Result<Listed, String> {
        let core = self.core.clone();
        let list = async move {
            let mut all = core.runs().await.map_err(|e| e.to_string())?;
            if let Some(open) = all.iter().find(|run| run.ended.is_none()) {
                // Opening any chat gives those their ending that broke off with an earlier app.
                core.chat(open.conversation)
                    .await
                    .map_err(|e| e.to_string())?;
                all = core.runs().await.map_err(|e| e.to_string())?;
            }
            Ok(Listed::new(&all, &ZonedDateTime::now()))
        };
        self.threads.run(list).await
    }

    async fn look(&self, run: &Run) -> Result<Timeline, String> {
        let (core, id, chat) = (self.core.clone(), run.id, ConversationId(run.chat.0));
        let works_for = run.works_for();
        let look = async move {
            let steps = steps_of(&core, (id, chat), None).await?;
            Ok(Timeline::new(steps, works_for))
        };
        self.threads.run(look).await
    }
}

/// The steps of a run, each helper with its own after it. `main` is when the run began that the user looks at, and how deep this
/// one is in it.
async fn steps_of(
    core: &Core,
    (run, chat): (RunId, ConversationId),
    main: Option<(Timestamp, usize)>,
) -> Result<Vec<Step>, String> {
    let events = core.events(run, Sequence(0)).await;
    let events = events.map_err(|e| e.to_string())?;
    let chat = core.chat(chat).await.map_err(|e| e.to_string())?;
    let Some(first) = events.first() else {
        return Ok(Vec::new());
    };
    let (began, depth) = main.unwrap_or((first.at, 0));
    let entries = chat.entries.iter().filter(|saved| saved.run == Some(run));
    let own = Steps::new(began, run, depth, entries).read(events);
    let mut all = Vec::new();
    for step in own {
        let helper = step.helper;
        all.push(step);
        if let Some(helper) = helper {
            let inside = Some((began, depth + 1));
            all.extend(Box::pin(steps_of(core, helper, inside)).await?);
        }
    }
    Ok(all)
}
