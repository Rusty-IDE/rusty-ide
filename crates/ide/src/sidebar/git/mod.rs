//! The Git repositories of the project. The user selects the one to work with. What changed in them is not shown yet.

mod panel;
mod view;

use std::{path::PathBuf, sync::Arc};

use gpui_kit::*;
use rusty_app::projects::Project;

use crate::shared::{follow, Shared};

/// See the module.
pub struct Repositories {
    shared: Shared,
    project: Arc<Project>,
    found: Entity<Vec<PathBuf>>,
    _follows: [Subscription; 2],
}

impl Repositories {
    pub fn new(shared: Shared, project: Arc<Project>, cx: &mut Context<Self>) -> Self {
        let found = follow(project.repositories(), cx);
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
