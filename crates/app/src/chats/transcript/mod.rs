//! What a chat shows, without saying how.
//!
//! # What it does
//! Turns the saved entries of a chat, and what is heard about its run, into a list of [`Item`]s. `live.rs` listens while a
//! run works.
//!
//! # Why it is built this way
//! It knows nothing about windows, so everything a chat can show is tested without one. Each change says which item it
//! concerns, because drawing the whole chat again for every word would be slow.

mod about;
mod live;
#[cfg(test)]
mod tests;

use rusty_core::{
    analysis::CODE_NOT_WORSE,
    protocol::{Entry, ReplyPart, RunOutcome, SavedEntry, ToolCallRequest, ToolOutcome},
};

pub use self::about::about;
use super::{limit::told, recipe::written};

/// One thing in a chat, from top to bottom.
#[derive(Debug, Clone, PartialEq)]
pub enum Item {
    /// The user wrote this.
    User(String),
    /// The agent wrote this, in Markdown.
    Answer(String),
    /// The agent used a tool.
    Tool(ToolUse),
    /// Something happened that the user may want to know.
    Note(String),
    /// Something went wrong.
    Problem(String),
}

/// One use of a tool.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolUse {
    call: String,
    /// The tool.
    pub name: String,
    /// What it works on, in a few words.
    pub about: String,
    /// What it said so far, or in the end.
    pub output: String,
    /// How far it is.
    pub state: ToolState,
}

/// How far a tool is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolState {
    Working,
    Done,
    Failed,
}

/// What is different now, for the one who draws it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    /// An item was added at the end.
    Added,
    /// This item is different.
    Changed(usize),
    /// This answer has more text at its end.
    Grew(usize, String),
    /// Everything from this one on is gone.
    CutFrom(usize),
    /// The run did not read these messages before it ended. They go back into the text field.
    NotRead(String),
    /// The list of chats is no longer right.
    ChatList,
}

/// The items of a chat.
#[derive(Debug, Default)]
pub struct Transcript {
    items: Vec<Item>,
    /// Where the reply begins that the model is writing now.
    reply: usize,
}

impl Transcript {
    /// A chat as it was saved.
    pub fn saved(entries: &[SavedEntry]) -> Self {
        let mut chat = Self::default();
        for saved in entries {
            chat.add_saved(&saved.entry);
        }
        // The app may have quit in the middle of a run.
        chat.stop_the_rest();
        chat.reply = chat.items.len();
        chat
    }

    /// Everything to show.
    pub fn items(&self) -> &[Item] {
        &self.items
    }

    /// Adds an item.
    pub fn add(&mut self, item: Item) -> Change {
        self.items.push(item);
        Change::Added
    }

    fn add_saved(&mut self, entry: &Entry) {
        match entry {
            Entry::User(message) => self.items.push(Item::User(written(message))),
            Entry::Reply(reply) => {
                let shown = reply.parts.iter().filter_map(|part| match part {
                    ReplyPart::Text(text) => Some(Item::Answer(text.clone())),
                    ReplyPart::ToolCall(call) => Some(Item::Tool(ToolUse::new(call))),
                    ReplyPart::Thinking(_) => None,
                });
                self.items.extend(shown);
            }
            Entry::ToolResult { call, outcome } => {
                self.tool_ended(&call.0, outcome);
            }
            Entry::Undone(undone) => {
                let text = format!("The work above was undone: {}", undone.why.0);
                self.items.push(Item::Note(text));
            }
            // The agent reads these. The user sees what comes of them.
            Entry::JobFinished(_)
            | Entry::SkillChosen(_)
            | Entry::WorkflowStarted(_)
            | Entry::WorkflowLeft
            | Entry::Goal(_)
            | Entry::Advice(_)
            | Entry::CarriedOver(_) => {}
        }
    }

    /// The run is over. What was heard while it worked does not say how a tool ended, but the saved entries do.
    pub fn over(&mut self, outcome: &RunOutcome, entries: &[SavedEntry]) -> Vec<Change> {
        let mut changes = Vec::new();
        for saved in entries {
            if let Entry::ToolResult { call, outcome } = &saved.entry {
                changes.extend(self.tool_ended(&call.0, outcome));
            }
        }
        changes.extend(self.stop_the_rest());
        changes.extend(ended(outcome).map(|item| self.add(item)));
        self.reply = self.items.len();
        changes
    }

    /// Tools that never ended, because the run was stopped.
    fn stop_the_rest(&mut self) -> Vec<Change> {
        let mut changes = Vec::new();
        for (place, item) in self.items.iter_mut().enumerate() {
            match item {
                Item::Tool(tool) if tool.state == ToolState::Working => {
                    tool.state = ToolState::Failed;
                    changes.push(Change::Changed(place));
                }
                _ => {}
            }
        }
        changes
    }

    fn tool_ended(&mut self, call: &str, outcome: &ToolOutcome) -> Option<Change> {
        self.change_tool(call, |tool| match outcome {
            ToolOutcome::Done { text, .. } => {
                tool.state = ToolState::Done;
                tool.output.clone_from(text);
            }
            ToolOutcome::Failed { text, .. } => {
                tool.state = ToolState::Failed;
                tool.output.clone_from(text);
            }
            ToolOutcome::Stopped { .. } => tool.state = ToolState::Failed,
        })
    }

    /// Changes the use of a tool. The last one comes first, because some models use the same id again.
    fn change_tool(&mut self, call: &str, change: impl FnOnce(&mut ToolUse)) -> Option<Change> {
        let tools = self.items.iter_mut().enumerate().rev();
        let mut tools = tools.filter_map(|(place, item)| match item {
            Item::Tool(tool) => Some((place, tool)),
            _ => None,
        });
        let (place, tool) = tools.find(|(_, tool)| tool.call == call)?;
        let before = tool.clone();
        change(tool);
        (*tool != before).then_some(Change::Changed(place))
    }
}

/// The places of what the user and the agent said with this text. Large and small letters are the same.
pub fn said_with(items: &[Item], wanted: &str) -> Vec<usize> {
    if wanted.is_empty() {
        return Vec::new();
    }
    let wanted = wanted.to_lowercase();
    let all = items.iter().enumerate();
    let found = all.filter(|(_, item)| match item {
        Item::User(text) | Item::Answer(text) => text.to_lowercase().contains(&wanted),
        Item::Tool(_) | Item::Note(_) | Item::Problem(_) => false,
    });
    found.map(|(place, _)| place).collect()
}

/// What it means that a finish check did not pass.
pub fn wrong(check: &str) -> String {
    match check {
        "no_failed_check" => "a check of the project fails".into(),
        "cases_closed" => "an investigation is still open".into(),
        CODE_NOT_WORSE => {
            "some of the changed code got worse, or breaks a rule of the project".into()
        }
        other => format!("the check {other} did not pass"),
    }
}

/// How the run ended, if the user would not know otherwise.
fn ended(outcome: &RunOutcome) -> Option<Item> {
    match outcome {
        RunOutcome::Completed { not_passed } if not_passed.is_empty() => None,
        RunOutcome::Completed { not_passed } => {
            let wrong: Vec<_> = not_passed.iter().map(|check| wrong(&check.0)).collect();
            Some(Item::Problem(format!(
                "Finished, but {}.",
                wrong.join("; ")
            )))
        }
        RunOutcome::Cancelled => Some(Item::Note("Stopped.".into())),
        RunOutcome::LimitReached(why) | RunOutcome::Stopped(why) | RunOutcome::Failed(why) => {
            Some(Item::Problem(why.0.clone()))
        }
        RunOutcome::UsedUp { why, until } => Some(Item::Problem(told(&why.0, *until))),
        RunOutcome::Interrupted => Some(Item::Problem("The run broke off.".into())),
    }
}

impl ToolUse {
    fn new(call: &ToolCallRequest) -> Self {
        Self {
            call: call.call.0.clone(),
            name: call.name.clone(),
            about: about(&call.arguments),
            output: String::new(),
            state: ToolState::Working,
        }
    }
}
