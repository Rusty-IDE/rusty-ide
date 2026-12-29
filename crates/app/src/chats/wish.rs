//! What the user wants for the next message, besides its text.

use serde::{Deserialize, Serialize};

use crate::changes::{OpenChanges, Stage};

use super::Work;

/// See the module. Only the mode stays for the messages after it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Wish {
    pub mode: Mode,
    /// Go on with this skill. Otherwise the open one stays.
    pub skill: Option<String>,
    pub workflow: Option<WorkflowWish>,
    pub goal: Option<GoalWish>,
}

/// What the agent may do.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    #[default]
    Work,
    Plan,
    Virtual,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkflowWish {
    /// Begin the one with this name, at its first step.
    Start(String),
    GiveUp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GoalWish {
    /// The message is the goal.
    Set,
    GiveUp,
}

impl Mode {
    pub const ALL: [Self; 3] = [Self::Work, Self::Plan, Self::Virtual];

    pub fn label(self) -> &'static str {
        match self {
            Self::Work => "Work",
            Self::Plan => "Plan only",
            Self::Virtual => "Virtual",
        }
    }

    pub fn about(self) -> &'static str {
        match self {
            Self::Work => "Changes files, and asks before it runs commands",
            Self::Plan => "Only looks, and answers with a plan",
            Self::Virtual => "Changes are drafts until you keep them. No commands",
        }
    }
}

impl Wish {
    /// What is left of it for the messages afterwards.
    pub(super) fn only_mode(&self) -> Self {
        Self {
            mode: self.mode,
            ..Self::default()
        }
    }

    /// Why this is not possible now, for the user. The core would refuse it, too, but then the message would be sent already.
    pub(super) fn why_not(&self, work: &Work, open: Option<&OpenChanges>) -> Option<&'static str> {
        self.mode_does_not_fit(open).or_else(|| {
            if matches!(self.workflow, Some(WorkflowWish::Start(_))) && self.mode != Mode::Work {
                Some("A workflow can only be started in the mode Work.")
            } else if self.goal == Some(GoalWish::Set) && self.mode == Mode::Plan {
                Some("With “Plan only” there is nothing to reach. Pick the mode Work or Virtual for a goal.")
            } else if self.leaves_workflow(work) && self.leaves_goal(work) {
                Some("A chat has a goal or follows a workflow, but not both. Give one of them up, or begin a new chat.")
            } else {
                None
            }
        })
    }

    /// Drafts and real changes are never open together, because nobody could undo them in a way that is easy to understand.
    fn mode_does_not_fit(&self, open: Option<&OpenChanges>) -> Option<&'static str> {
        match open?.stage {
            Stage::Drafts if self.mode != Mode::Virtual => {
                Some("Keep or discard the drafts first. Then you can change the mode.")
            }
            Stage::Unfinished if self.mode == Mode::Virtual => {
                Some("Keep or undo the open changes first. Then you can use Virtual.")
            }
            Stage::Drafts | Stage::Unfinished | Stage::Finished => None,
        }
    }

    /// Whether the chat follows a workflow afterwards.
    fn leaves_workflow(&self, work: &Work) -> bool {
        match self.workflow {
            Some(WorkflowWish::Start(_)) => true,
            Some(WorkflowWish::GiveUp) => false,
            None => work.workflow().is_some_and(|workflow| workflow.is_open),
        }
    }

    fn leaves_goal(&self, work: &Work) -> bool {
        match self.goal {
            Some(GoalWish::Set) => true,
            Some(GoalWish::GiveUp) => false,
            None => work.goal().is_some_and(|goal| goal.is_open),
        }
    }
}
