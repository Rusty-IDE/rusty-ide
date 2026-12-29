//! All Git repositories of the project, and how each of them is. The user selects the one to work with, and `work/` shows what is
//! changed in it.

mod panel;
mod view;
mod work;

use std::{collections::HashMap, path::PathBuf, sync::Arc};

use gpui_kit::*;
use rusty_app::{git::Repository, projects::Project};

use crate::{
    shared::{follow, Shared},
    sidebar::OpenTab,
};

use self::work::Work;

/// See the module.
pub struct Repositories {
    shared: Shared,
    project: Arc<Project>,
    found: Entity<Vec<Repository>>,
    /// For each repository that was selected since the project was opened.
    works: HashMap<PathBuf, Entity<Work>>,
    _follows: [Subscription; 2],
}

impl Repositories {
    pub fn new(
        shared: Shared,
        project: Arc<Project>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let found = follow(project.repositories().changes(), cx);
        let mut panel = Self {
            project,
            works: HashMap::new(),
            _follows: [
                cx.observe_in(&found, window, |panel, _, window, cx| {
                    panel.changed(window, cx);
                }),
                cx.observe_in(&shared.state, window, |panel, _, window, cx| {
                    panel.changed(window, cx);
                }),
            ],
            shared,
            found,
        };
        panel.changed(window, cx);
        panel
    }

    /// Forgets repositories that are gone, and is ready for the selected one.
    fn changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.notify();
        let all = self.found.read(cx);
        self.works
            .retain(|folder, _| all.iter().any(|one| one.folder == *folder));
        let selected = self.shared.state.read(cx).repository.clone();
        let selected = selected.filter(|folder| all.iter().any(|one| one.folder == *folder));
        let Some(folder) = selected.filter(|folder| !self.works.contains_key(folder)) else {
            return;
        };
        let (project, shared) = (self.project.clone(), self.shared.clone());
        let work =
            cx.new(|cx| Work::new(folder.clone(), project, shared, &self.found, (window, cx)));
        // It lives as long as the work.
        cx.subscribe(&work, |_, _, wanted: &OpenTab, cx| {
            cx.emit(OpenTab(wanted.0.clone()));
        })
        .detach();
        self.works.insert(folder, work);
    }

    fn selected(&self, cx: &App) -> Option<&Entity<Work>> {
        let folder = self.shared.state.read(cx).repository.as_ref()?;
        self.works.get(folder)
    }
}
