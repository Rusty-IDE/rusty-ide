//! All Git repositories of the project, and how each of them is. The user selects the one to work with, and `work/` shows what is
//! changed in it.

mod panel;
mod view;
mod work;

use std::{collections::HashMap, path::PathBuf, sync::Arc};

use gpui_kit::{
    component::select::{SelectEvent, SelectState},
    *,
};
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
    picker: Entity<SelectState<view::RepositoryChoices>>,
    query: std::rc::Rc<std::cell::RefCell<String>>,
    shown: Vec<Repository>,
    /// For each repository that was selected since the project was opened.
    works: HashMap<PathBuf, Entity<Work>>,
    _follows: [Subscription; 3],
}

impl Repositories {
    pub fn new(
        shared: Shared,
        project: Arc<Project>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let found = follow(project.repositories().changes(), cx);
        let query = std::rc::Rc::new(std::cell::RefCell::new(String::new()));
        let picker = cx.new(|cx| {
            let items = view::RepositoryChoices::new(Vec::new(), query.clone());
            SelectState::new(items, None, window, cx).searchable(true)
        });
        let mut panel = Self {
            project,
            picker: picker.clone(),
            query,
            shown: Vec::new(),
            works: HashMap::new(),
            _follows: [
                cx.observe_in(&found, window, |panel, _, window, cx| {
                    panel.changed(window, cx);
                }),
                cx.observe_in(&shared.state, window, |panel, _, window, cx| {
                    panel.changed(window, cx);
                }),
                cx.subscribe_in(&picker, window, |panel, _, event, _, _| {
                    let SelectEvent::Confirm(Some(folder)) = event else {
                        return;
                    };
                    panel
                        .shared
                        .app
                        .state
                        .change(|state| state.repository = Some(folder.clone()));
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
        let all = self.found.read(cx).clone();
        self.sync_picker(&all, window, cx);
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

    fn sync_picker(&mut self, all: &[Repository], window: &mut Window, cx: &mut Context<Self>) {
        let items = (self.shown != all).then(|| {
            all.iter()
                .cloned()
                .map(view::RepositoryChoice)
                .collect::<Vec<_>>()
        });
        self.shown = all.to_vec();
        let selected = self.shared.state.read(cx).repository.clone();
        self.picker.update(cx, |picker, cx| {
            let filtered = items.map(|items| {
                let items = view::RepositoryChoices::new(items, self.query.clone());
                let filter = items.filter_handle();
                picker.set_items(items, window, cx);
                filter
            });
            if picker.selected_value() != selected.as_ref() {
                if let Some(folder) = &selected {
                    picker.set_selected_value(folder, window, cx);
                } else {
                    picker.set_selected_index(None, window, cx);
                }
            }
            if let Some(filter) = filtered {
                filter.restore();
            }
        });
    }

    fn selected(&self, cx: &App) -> Option<&Entity<Work>> {
        let folder = self.shared.state.read(cx).repository.as_ref()?;
        self.works.get(folder)
    }
}
