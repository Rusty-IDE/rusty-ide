//! Specs: Markdown files that say what a change is for, before it is built.
//!
//! # What it does
//! A change is a folder with a spec, a design and tasks. When it is built, its requirements become part of the capabilities,
//! which say what the project can do now. `place.rs` knows where all of it is, `read.rs` reads it into [`Entry`]s, `head.rs` and
//! `tasks.rs` understand the two files with a form, `new_change.rs` begins a change, and `step.rs` is what the agent does next.
//!
//! # State it owns
//! None. The files are all there is, so a person, Git and any agent can work with them.
//!
//! # Why it is built this way
//! - The files have the form of the first Rusty, so the changes that were begun there go on.
//! - Only the agent writes specs, designs and capabilities, with the skill `spec` of the core. The app makes the first files
//!   and ticks tasks.
//! - Nothing here is ever given to a chat by itself. Specs are for those who want them.
//!
//! # Known weaknesses
//! - The app does not check whether a spec is complete, or whether its tasks cover it. The agent does.
//! - Notes in the folder `tasks` of a change, which the first Rusty wrote, are not shown.

mod head;
mod new_change;
mod place;
mod read;
mod step;
mod tasks;
#[cfg(test)]
mod tests;

use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

pub use self::{
    head::Status,
    new_change::NewChange,
    read::{Change, Document, Entry, Kind},
    step::Step,
    tasks::Task,
};
use crate::{files::Changed, git::Git, threads::blocking, Threads};

/// The specs of a project and its repositories. All errors are for the user. Cheap to share.
#[derive(Clone)]
pub struct Specs {
    pub(crate) git: Arc<dyn Git>,
    pub(crate) threads: Threads,
}

impl Specs {
    /// For the made-up projects of tests, too.
    pub fn new(git: Arc<dyn Git>, threads: Threads) -> Self {
        Self { git, threads }
    }

    /// Everything there is for a repository, or for the folder around several. Nothing when it has no specs.
    pub async fn read(&self, folder: PathBuf) -> Result<Vec<Entry>, String> {
        let read = move || read::entries(&place::specs_of(&folder));
        self.threads.run(blocking(read)).await
    }

    /// Whether there are any.
    pub fn has_some(folder: &Path) -> bool {
        place::is_specs(&place::specs_of(folder))
    }

    /// Whether a change of the disk can make a difference to them.
    pub fn may_differ(folder: &Path, changed: &Changed) -> bool {
        let specs = place::specs_of(folder);
        changed.has(&specs) || changed.is_below(&specs)
    }

    /// The text of a document, without what is only for programs.
    pub async fn text(&self, file: PathBuf) -> Result<String, String> {
        let read = move || Ok(head::without(&read::text(&file)?).to_owned());
        self.threads.run(blocking(read)).await
    }

    /// Begins a change, and says in which folder it is. It gets a branch first if the user wants one, so its files are there.
    pub async fn begin(&self, folder: PathBuf, new: NewChange) -> Result<PathBuf, String> {
        let (git, specs) = (self.git.clone(), place::specs_of(&folder));
        let begin = async move {
            let named = new_change::name(&specs, &new.title)?;
            if let Some(order) = new.branch_order(&named) {
                git.run(&folder, order).await?;
            }
            blocking(move || new_change::write(&specs, &named, &new)).await
        };
        self.threads.run(begin).await
    }

    /// Marks a task as done, or as open again.
    pub async fn tick(&self, file: PathBuf, task: Task) -> Result<(), String> {
        let tick = move || tasks::tick(&file, &task);
        self.threads.run(blocking(tick)).await
    }
}
