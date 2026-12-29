//! All Git repositories of the project, and how each of them is. The user selects the one to work with.

mod panel;
mod view;

use std::sync::Arc;

use gpui_kit::*;
use rusty_app::{git::Repository, projects::Project};

use crate::shared::{follow, Shared};

/// See the module.
pub struct Repositories {
    shared: Shared,
    project: Arc<Project>,
    found: Entity<Vec<Repository>>,
    _follows: [Subscription; 2],
}

impl Repositories {
    pub fn new(shared: Shared, project: Arc<Project>, cx: &mut Context<Self>) -> Self {
        let found = follow(project.repositories().changes(), cx);
        Self {
            project,
            _follows: [
                cx.observe(&found, |_, _, cx| cx.notify()),
                cx.observe(&shared.state, |_, _, cx| cx.notify()),
            ],
            shared,
            found,
        }
    }
}
