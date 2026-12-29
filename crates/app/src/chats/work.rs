//! What a chat works on: its skill, its tasks, its workflow and its goal.

use rusty_core::{
    front_door::OpenChat,
    protocol::{GoalVerdict, OpenGoal, OpenWorkflow, SkillName, StepEnd, TaskState, WorkNotes},
};

/// See the module. The core works it out from the chat, so this is only a copy to show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Work {
    skill: SkillName,
    notes: WorkNotes,
}

/// A task of the agent, or a step of a workflow.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub text: String,
    pub state: LineState,
    /// What the user should know about it. Often empty.
    pub note: &'static str,
}

/// How far a [`Line`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineState {
    Open,
    Started,
    Done,
    /// The user has to do something first.
    Waits,
    LeftOut,
}

/// The workflow of a chat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShownWorkflow {
    pub name: String,
    pub title: String,
    pub steps: Vec<Line>,
    /// Whether a step is left.
    pub is_open: bool,
}

/// The goal of a chat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShownGoal {
    /// What should be reached.
    pub text: String,
    /// How far it is, in a few words.
    pub progress: String,
    /// What the last review found.
    pub review: Option<String>,
    /// Whether it is not reached yet.
    pub is_open: bool,
}

impl Default for Work {
    /// That of a new chat.
    fn default() -> Self {
        Self {
            skill: SkillName::usual(),
            notes: WorkNotes::default(),
        }
    }
}

impl From<OpenChat> for Work {
    fn from(chat: OpenChat) -> Self {
        Self {
            skill: chat.open_skill,
            notes: chat.notes,
        }
    }
}

impl Work {
    /// The skill that is open. The agent can open another one by itself.
    pub fn skill(&self) -> &str {
        &self.skill.0
    }

    /// The task list of the agent.
    pub fn tasks(&self) -> Vec<Line> {
        let tasks = self.notes.tasks.iter().map(|task| Line {
            text: task.text.clone(),
            state: match task.state {
                TaskState::Open => LineState::Open,
                TaskState::Started => LineState::Started,
                TaskState::Done => LineState::Done,
                TaskState::Waiting => LineState::Waits,
                TaskState::Cancelled => LineState::LeftOut,
            },
            note: "",
        });
        tasks.collect()
    }

    /// The workflow the chat follows, or the one that was finished since the last message.
    pub fn workflow(&self) -> Option<ShownWorkflow> {
        let open = self.notes.workflow.as_ref()?;
        Some(ShownWorkflow {
            name: open.workflow.name.0.clone(),
            title: open.workflow.title.clone(),
            steps: steps(open),
            is_open: open.current().is_some(),
        })
    }

    /// The goal of the chat, or the one that was reached since the last message.
    pub fn goal(&self) -> Option<ShownGoal> {
        let goal = self.notes.goal.as_ref()?;
        Some(ShownGoal {
            text: goal.said.first().cloned().unwrap_or_default(),
            progress: progress(goal),
            review: goal.reviews.last().map(|review| review.text.clone()),
            is_open: goal.is_open(),
        })
    }

    /// The user goes on, so what is finished needs no place any more.
    pub(super) fn put_away_finished(&mut self) {
        self.keep_finished_of(&Self::default());
    }

    /// Takes in what the core says now. It remembers finished work for ever, but here it is shown only when the user saw how
    /// it was finished.
    pub(super) fn update(&mut self, mut now: Self) {
        now.keep_finished_of(self);
        *self = now;
    }

    /// Forgets what is finished, unless it was there before.
    fn keep_finished_of(&mut self, before: &Self) {
        let (workflow, goal) = (&mut self.notes.workflow, &mut self.notes.goal);
        if before.notes.workflow.is_none() {
            workflow.take_if(|workflow| workflow.current().is_none());
        }
        if before.notes.goal.is_none() {
            goal.take_if(|goal| !goal.is_open());
        }
    }
}

fn steps(open: &OpenWorkflow) -> Vec<Line> {
    let steps = open.workflow.steps.iter().enumerate();
    let steps = steps.map(|(place, step)| {
        let (state, note) = match open.done.get(place).map(|done| done.end) {
            Some(StepEnd::Proven) => (LineState::Done, ""),
            Some(StepEnd::Agreed) => (LineState::Done, "You agreed"),
            Some(StepEnd::NotProven) => (LineState::Done, "Not proven, only the agent says so"),
            Some(StepEnd::Skipped) => (LineState::LeftOut, "Left out, you agreed"),
            None => {
                let is_current = place == open.done.len();
                let state = if is_current {
                    LineState::Started
                } else {
                    LineState::Open
                };
                let asks = step.asks_user.then_some("Asks you before it ends");
                (state, asks.unwrap_or_default())
            }
        };
        Line {
            text: step.title.clone(),
            state,
            note,
        }
    });
    steps.collect()
}

fn progress(goal: &OpenGoal) -> String {
    let Some(last) = goal.reviews.last() else {
        return "Not reviewed yet".into();
    };
    let found = match last.verdict {
        GoalVerdict::Done => "reached",
        GoalVerdict::Nearer => "getting nearer",
        GoalVerdict::NotNearer => "no progress",
        GoalVerdict::Blocked => "needs you",
    };
    format!("Review {}: {found}", goal.reviews.len())
}
