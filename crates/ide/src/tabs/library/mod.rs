//! The skills or the workflows of the project. Both are files on a [`Shelf`], so one page shows either.
//!
//! What there is comes from the shared state, which follows the files. A file is edited in a tab of its own.

mod tab;
mod view;

use std::{future::Future, path::PathBuf, sync::Arc};

use gpui_kit::*;
use rusty_app::{
    library::{Listed, Shelf},
    projects::Project,
};

use crate::{
    name::{self, Question},
    shared::Shared,
};

/// Which files the page shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Skills,
    Workflows,
}

/// See the module.
pub struct LibraryPage {
    kind: Kind,
    shelf: Arc<dyn Shelf>,
    shared: Shared,
    _follows: Subscription,
}

/// What the user wants to do now. The page opens nothing itself.
pub enum Wanted {
    Edit(PathBuf),
    /// Talk to the agent, with this skill.
    Chat(&'static str),
}

impl EventEmitter<Wanted> for LibraryPage {}

impl LibraryPage {
    pub fn new(kind: Kind, project: &Project, shared: Shared, cx: &mut Context<Self>) -> Self {
        let library = project.library();
        let shelf = match kind {
            Kind::Skills => &library.skills,
            Kind::Workflows => &library.workflows,
        };
        Self {
            kind,
            shelf: shelf.clone(),
            _follows: cx.observe(&shared.state, |_, _, cx| cx.notify()),
            shared,
        }
    }

    fn listed(&self, cx: &App) -> Arc<Listed> {
        let state = self.shared.state.read(cx);
        match self.kind {
            Kind::Skills => state.skills.clone(),
            Kind::Workflows => state.workflows.clone(),
        }
    }

    fn want_new(&self, window: &mut Window, cx: &mut Context<Self>) {
        let title = match self.kind {
            Kind::Skills => "What should the skill be called?",
            Kind::Workflows => "What should the workflow be called?",
        };
        let question = Question {
            title: title.into(),
            name: String::new(),
            yes: "Create",
        };
        let page = cx.entity();
        let create = move |typed: &str, cx: &mut App| {
            if typed.trim().is_empty() {
                return Err("Give it a name.".into());
            }
            let title = typed.to_owned();
            page.update(cx, |page, cx| {
                let shelf = page.shelf.clone();
                page.edit(async move { shelf.create(title).await }, cx);
            });
            Ok(())
        };
        name::ask(question, create, window, cx);
    }

    fn customize(&self, name: String, cx: &mut Context<Self>) {
        let shelf = self.shelf.clone();
        self.edit(async move { shelf.customize(name).await }, cx);
    }

    /// Opens a file once it is made.
    fn edit(
        &self,
        made: impl Future<Output = Result<PathBuf, String>> + 'static,
        cx: &mut Context<Self>,
    ) {
        cx.spawn(async move |page, cx| {
            let made = made.await;
            page.update(cx, |page, cx| match made {
                Ok(file) => cx.emit(Wanted::Edit(file)),
                Err(why) => page.shared.tell(why, cx),
            })
        })
        .detach_and_log_err(cx);
    }
}
