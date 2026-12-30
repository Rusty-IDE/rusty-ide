//! Says in the words of the core what the user wants with a message.

use rusty_core::{
    analysis::CODE_NOT_WORSE,
    protocol::{
        self, CheckName, GoalChoice, MessagePart, ModelChoice, ModelName, ModelRef, SkillName,
        UserMessage, WorkflowChoice, WorkflowName,
    },
    recipe::{Recipe, RecipeBuilder, WantedTools},
};

use super::{GoalWish, Message, Mode, Wish, WorkflowWish};

/// What must be true before the agent may say that it is done.
const FINISH_CHECKS: [&str; 3] = ["no_failed_check", "cases_closed", CODE_NOT_WORSE];

/// The same for its task list. In plan mode the list says what somebody does later.
const TASK_CHECKS: [&str; 2] = ["tasks_done", "tasks_not_dropped"];

pub fn recipe(said: &Message) -> Recipe {
    let model = ModelChoice::One(ModelRef {
        integration: said.provider.integration(),
        model: ModelName(said.model.clone()),
        credential: said.provider.credential(),
        effort: said.effort,
    });
    let Wish {
        mode,
        skill,
        workflow,
        goal,
    } = said.wish.clone();
    let of_tasks = TASK_CHECKS.iter().filter(|_| mode != Mode::Plan);
    let checks = FINISH_CHECKS.iter().chain(of_tasks);
    let checks = checks.map(|name| CheckName((*name).into()));
    let (chat, message) = (said.chat.into(), message(&said.text));
    let mut recipe = RecipeBuilder::new(chat, message, model, WantedTools::Usual)
        .mode(mode.into())
        .finish_checks(checks.collect());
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

pub fn message(text: &str) -> UserMessage {
    UserMessage {
        parts: vec![MessagePart::Text(text.into())],
    }
}
