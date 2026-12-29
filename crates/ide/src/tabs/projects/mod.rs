//! The folders to open.

mod tab;
mod view;

use std::path::PathBuf;

use gpui_kit::*;
use rusty_app::projects::Place;

use crate::shared::{follow, Shared};

/// The user wants to open this folder. The page opens nothing itself.
pub struct OpenFolder(pub PathBuf);

/// See the module.
pub struct ProjectsPage {
    shared: Shared,
    place: Entity<Place>,
    _follows: Subscription,
}

impl EventEmitter<OpenFolder> for ProjectsPage {}

impl ProjectsPage {
    pub fn new(shared: Shared, cx: &mut Context<Self>) -> Self {
        let place = follow(shared.app.projects.place(), cx);
        Self {
            shared,
            _follows: cx.observe(&place, |_, _, cx| cx.notify()),
            place,
        }
    }

    /// Lets the user pick a folder, and opens it.
    fn pick_folder(&mut self, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Open".into()),
        });
        cx.spawn(async move |page, cx| {
            if let Ok(Ok(Some(folders))) = picked.await {
                for folder in folders {
                    page.update(cx, |page, cx| page.open(folder, cx))?;
                }
            }
            anyhow::Ok(())
        })
        .detach_and_log_err(cx);
    }

    fn open(&mut self, folder: PathBuf, cx: &mut Context<Self>) {
        cx.emit(OpenFolder(folder));
    }
}
