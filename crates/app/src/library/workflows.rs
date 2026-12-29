//! Work that the user repeats, step by step.

use std::path::PathBuf;

use async_trait::async_trait;
use rusty_core::{front_door::Core, protocol::Workflow, workflows::WORKFLOWS_FOLDER};

use crate::{threads::blocking, Threads};

use super::{file_name, write_new, Item, Listed, Origin, Shelf};

/// See the module.
pub struct Workflows {
    pub core: Core,
    pub project: PathBuf,
    pub threads: Threads,
}

impl Workflows {
    fn file(&self, name: &str) -> PathBuf {
        let folder = self.project.join(WORKFLOWS_FOLDER);
        folder.join(format!("{name}.md"))
    }

    fn item(&self, workflow: Workflow) -> Item {
        let steps: Vec<_> = workflow.steps.into_iter().map(|step| step.title).collect();
        Item {
            origin: Origin::Project(Some(self.file(&workflow.name.0))),
            name: workflow.name.0,
            title: workflow.title,
            about: steps.join(" → "),
            can_pick: true,
        }
    }
}

#[async_trait]
impl Shelf for Workflows {
    async fn list(&self) -> Listed {
        let found = self.core.workflows().await;
        let items = found.workflows.into_iter().map(|one| self.item(one));
        Listed {
            items: items.collect(),
            problems: found.problems.into_iter().map(|why| why.0).collect(),
        }
    }

    async fn create(&self, title: String) -> Result<PathBuf, String> {
        let file = self.file(&file_name(&title)?);
        let text = format!(
            "\
# {}
What counts for all steps.

## First step
What to do. Below it, a line such as \"- done when: `npm test`\" proves the step with a command.
A line \"- ask me\" lets you agree before the next step begins.
- ask me
",
            title.trim()
        );
        let write = move || write_new(&file, &text).map(|()| file);
        self.threads.run(blocking(write)).await
    }

    /// No workflow comes with Rusty.
    async fn customize(&self, name: String) -> Result<PathBuf, String> {
        Ok(self.file(&name))
    }
}
