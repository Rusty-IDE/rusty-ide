//! What the user can type after a "/".

use super::{Conversation, GoalWish, Wish};

/// Something to type instead of a plain message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Command {
    /// With the "/".
    pub name: &'static str,
    /// What has to follow, for the user.
    pub then: &'static str,
    pub about: &'static str,
    kind: Kind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Goal,
    Investigate,
}

const ALL: [Command; 2] = [
    Command {
        name: "/goal",
        then: "what should be reached",
        about: "The agent works until a reviewer agrees that it is reached",
        kind: Kind::Goal,
    },
    Command {
        name: "/investigate",
        then: "a question",
        about: "Finds out how something behaves, or why it does not work",
        kind: Kind::Investigate,
    },
];

/// The commands that begin like this text. None once the name is complete and more follows.
pub fn commands_for(text: &str) -> Vec<Command> {
    let fits = |command: &Command| text.starts_with('/') && command.name.starts_with(text);
    ALL.into_iter().filter(fits).collect()
}

impl Conversation {
    /// What the message is without a command, and what the user wants with it.
    pub(super) fn understood(&self, text: String) -> Result<(String, Wish), String> {
        if self.spot.is_some() {
            // It has no commands. What begins with a "/" may well be code.
            return Ok((text, self.wish.only_mode()));
        }
        let command = read(&text)?;
        if self.is_working() {
            // It joins the run, which goes on as it began.
            return match command {
                Some(_) => Err("Wait until the agent is done, or stop it first.".into()),
                None => Ok((text, self.wish.only_mode())),
            };
        }
        let mut wish = self.wish.clone();
        let text = match command {
            None => text,
            Some((Kind::Goal, goal)) => {
                wish.goal = Some(GoalWish::Set);
                goal
            }
            Some((Kind::Investigate, question)) => {
                wish.skill = Some("investigation".into());
                question
            }
        };
        match self.why_not(&wish) {
            Some(why) => Err(why.into()),
            None => Ok((text, wish)),
        }
    }
}

/// The command in this text and what follows it. `None` for a plain message, such as one that begins with a path.
fn read(text: &str) -> Result<Option<(Kind, String)>, String> {
    let (name, rest) = text.split_once(char::is_whitespace).unwrap_or((text, ""));
    let Some(command) = ALL.iter().find(|command| command.name == name) else {
        return Ok(None);
    };
    let rest = rest.trim();
    if rest.is_empty() {
        return Err(format!("Write {} after {name}.", command.then));
    }
    Ok(Some((command.kind, rest.into())))
}
