//! The files of the project, as a tree.
//!
//! A folder is read when it is opened, so a big project costs no more than a small one. The tree is read again after a run of
//! the agent, and when the user wants it. It does not notice what other programs change.

mod panel;
mod view;

use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    sync::Arc,
};

use gpui_kit::{
    component::tree::{TreeEvent, TreeItem, TreeState},
    *,
};
use rusty_app::{files::Entry, projects::Project};

use crate::shared::Shared;

/// See the module.
pub struct FileTree {
    shared: Shared,
    project: Arc<Project>,
    /// What is in the folders that were read.
    read: HashMap<PathBuf, Vec<Entry>>,
    /// The folders whose content is shown.
    open: HashSet<PathBuf>,
    tree: Entity<TreeState>,
    _follows: Subscription,
}

impl FileTree {
    /// The tree is empty until the panel is mounted.
    pub fn new(shared: Shared, project: Arc<Project>, cx: &mut Context<Self>) -> Self {
        let tree = cx.new(|cx| TreeState::new(cx));
        let follows = cx.subscribe(&tree, |files, _, event, cx| match event {
            TreeEvent::Expanded(folder) => {
                let folder = PathBuf::from(folder.as_ref());
                files.open.insert(folder.clone());
                files.read(folder, cx);
            }
            TreeEvent::Collapsed(folder) => {
                files.open.remove(Path::new(folder.as_ref()));
            }
        });
        Self {
            shared,
            project,
            read: HashMap::new(),
            open: HashSet::new(),
            tree,
            _follows: follows,
        }
    }

    /// Reads every folder again that is shown.
    fn read_all(&self, cx: &mut Context<Self>) {
        self.read(self.project.folder().into(), cx);
        for folder in &self.open {
            self.read(folder.clone(), cx);
        }
    }

    fn read(&self, folder: PathBuf, cx: &mut Context<Self>) {
        let files = self.project.files().clone();
        cx.spawn(async move |tree, cx| {
            let read = files.list(folder.clone()).await;
            tree.update(cx, |tree, cx| tree.was_read(folder, read, cx))
        })
        .detach_and_log_err(cx);
    }

    fn was_read(
        &mut self,
        folder: PathBuf,
        read: Result<Vec<Entry>, String>,
        cx: &mut Context<Self>,
    ) {
        match read {
            Ok(entries) => {
                self.read.insert(folder, entries);
            }
            // It was open, and is gone now.
            Err(_) if !folder.exists() => {
                self.open.remove(&folder);
                self.read.remove(&folder);
            }
            Err(why) => self.shared.tell(format!("{}: {why}", folder.display()), cx),
        }
        let items = self.items(self.project.folder());
        self.tree.update(cx, |tree, cx| tree.set_items(items, cx));
    }

    /// The lines for what is in a folder, as far as it was read.
    fn items(&self, folder: &Path) -> Vec<TreeItem> {
        let entries = self.read.get(folder).into_iter().flatten();
        let items = entries.map(|entry| {
            let id = entry.path.to_string_lossy().into_owned();
            let item = TreeItem::new(id, entry.name.clone()).folder(entry.is_folder);
            if self.open.contains(&entry.path) {
                item.expanded(true).children(self.items(&entry.path))
            } else {
                item
            }
        });
        items.collect()
    }
}
