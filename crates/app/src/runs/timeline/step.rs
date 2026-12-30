//! What a step is.

use std::time::Duration;

use rusty_core::protocol::{ConversationId, RunId, SavedEvent};

/// Something that happened in a run.
#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    /// Which one it is. It stays the same while more of the run is read.
    pub id: StepId,
    pub kind: Kind,
    /// What it is, such as the tool.
    pub name: String,
    /// What it was about, in one line.
    pub about: String,
    pub how: How,
    /// When it began, after the beginning of the run.
    pub from: Duration,
    /// How long it took. `None` while it works.
    pub took: Option<Duration>,
    /// 0 in the run itself, 1 in its helper, 2 in a helper of that.
    pub depth: usize,
    /// Everything there is to know about it.
    pub sections: Vec<Section>,
    /// The run and the chat of the helper that began here.
    pub(in crate::runs) helper: Option<(RunId, ConversationId)>,
    pub(super) events: Vec<SavedEvent>,
}

impl Step {
    /// A step that begins, so long after the beginning of the run.
    pub fn new(id: StepId, kind: Kind, name: impl Into<String>, from: Duration) -> Self {
        Self {
            id,
            kind,
            name: name.into(),
            about: String::new(),
            how: How::Working,
            from,
            took: None,
            depth: 0,
            sections: Vec::new(),
            helper: None,
            events: Vec::new(),
        }
    }

    /// When it ended, after the beginning of the run. While it works, that is when it began.
    pub fn end(&self) -> Duration {
        self.from + self.took.unwrap_or_default()
    }

    /// What the core saved about it, as JSON.
    pub fn saved(&self) -> String {
        serde_json::to_string_pretty(&self.events).unwrap_or_else(|why| why.to_string())
    }

    /// Adds a section, unless there is nothing in it.
    pub(super) fn tell(&mut self, title: &'static str, content: Content) {
        let is_empty = match &content {
            Content::Text(text) | Content::Code(text) => text.trim().is_empty(),
            Content::Rows(rows) => rows.is_empty(),
        };
        if !is_empty {
            self.sections.push(Section { title, content });
        }
    }
}

/// The run a step belongs to, and the number of its first event there.
pub type StepId = (RunId, u64);

/// What kind of work a step is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Model,
    Tool,
    /// Somebody was asked whether something may be done.
    Approval,
    /// The core looked whether the work is really done.
    Check,
    /// Work in the background, such as a build.
    Job,
    /// Another agent that did a part.
    Helper,
    Pause,
    /// Something that happened in one moment.
    Note,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum How {
    Working,
    Done,
    /// It did not work, or was refused.
    Failed,
    /// The run was over before it ended.
    Stopped,
}

/// A part of what is known about a step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    pub title: &'static str,
    pub content: Content,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Content {
    /// Somebody wrote this.
    Text(String),
    /// Every character has its place, as in the output of a program.
    Code(String),
    Rows(Vec<Row>),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Row {
    pub name: String,
    pub value: String,
    /// What is special about it. Often empty.
    pub note: String,
}

impl Row {
    pub(super) fn new(name: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            value: value.into(),
            note: String::new(),
        }
    }

    pub(super) fn note(mut self, note: impl Into<String>) -> Self {
        self.note = note.into();
        self
    }
}
