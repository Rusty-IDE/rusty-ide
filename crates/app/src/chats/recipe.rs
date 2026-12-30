//! Says in the words of the core what the user wants with a message.

use rusty_core::{
    analysis::CODE_NOT_WORSE,
    protocol::{
        self, CheckName, GoalChoice, McpServer, MessagePart, SkillName, ToolName, UserMessage,
        WorkflowChoice, WorkflowName,
    },
    recipe::{Recipe, RecipeBuilder, WantedTools},
};

use crate::search::has_mention;

use super::{GoalWish, Message, Mode, Spot, Wish, WorkflowWish};

/// What must be true before the agent may say that it is done.
const FINISH_CHECKS: [&str; 3] = ["no_failed_check", "cases_closed", CODE_NOT_WORSE];

/// The same for its task list. In plan mode the list says what somebody does later.
const TASK_CHECKS: [&str; 2] = ["tasks_done", "tasks_not_dropped"];

/// The tool with which the agent goes on with another skill.
const SWITCH_SKILL: &str = "switch_skill";

pub fn recipe(said: &Message, servers: Vec<McpServer>) -> Recipe {
    let Wish {
        mode,
        skill,
        workflow,
        goal,
    } = said.wish.clone();
    let of_tasks = TASK_CHECKS.iter().filter(|_| mode != Mode::Plan);
    let checks = FINISH_CHECKS.iter().chain(of_tasks);
    let checks = checks.map(|name| CheckName((*name).into()));
    let (chat, crew) = (said.chat.into(), &said.crew);
    let mut recipe = RecipeBuilder::new(chat, message(said), crew.answers.clone(), tools(said))
        .mode(mode.into())
        .mcp_servers(servers)
        .finish_checks(checks.collect())
        .smart_tools(crew.smart_tools)
        .secrets(crew.secrets);
    if let Some(model) = &crew.small_model {
        recipe = recipe.small_model(model.clone());
    }
    if let Some(skill) = skill {
        recipe = recipe.skill(SkillName(skill));
    }
    if let Some(workflow) = workflow {
        recipe = recipe.workflow(match workflow {
            WorkflowWish::Start(name) => WorkflowChoice::Start(WorkflowName(name)),
            WorkflowWish::GiveUp => WorkflowChoice::Leave,
        });
    }
    if let Some(goal) = goal {
        recipe = recipe.goal(match goal {
            GoalWish::Set => GoalChoice::Set,
            GoalWish::GiveUp => GoalChoice::Leave,
        });
    }
    recipe.build()
}

impl From<Mode> for protocol::Mode {
    fn from(mode: Mode) -> Self {
        match mode {
            Mode::Work => Self::Execute,
            Mode::Plan => Self::Plan,
            Mode::Virtual => Self::Virtual,
        }
    }
}

/// An inline chat stays with the skill that builds.
fn tools(said: &Message) -> WantedTools {
    if said.spot.is_some() {
        WantedTools::AllBut(vec![ToolName(SWITCH_SKILL.into())])
    } else {
        WantedTools::Usual
    }
}

/// Goes with a message that names a file or folder with an `@`.
const MENTIONS: &str =
    "(A path after an @ is a file or folder of the project. The @ is not a part of it.)";

/// What the user wrote, and then what the agent should know about it.
pub fn message(said: &Message) -> UserMessage {
    let spot = said.spot.as_ref().map(Spot::told);
    let mentions = has_mention(&said.text).then(|| MENTIONS.into());
    let texts = [Some(said.text.clone()), mentions, spot]
        .into_iter()
        .flatten();
    UserMessage {
        parts: texts.map(MessagePart::Text).collect(),
    }
}

/// What the user wrote, without the rest.
pub fn written(message: &UserMessage) -> String {
    let first = message.parts.first();
    let first = first.map(|MessagePart::Text(text)| text.clone());
    first.unwrap_or_default()
}
