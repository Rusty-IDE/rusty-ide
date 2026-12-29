//! What the user can have done with a repository.

use std::path::Path;

use crate::{files::Documents, projects::Project};

use super::{List, ListedFile};

/// Something to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Order {
    /// Puts files into the next commit, as they are now.
    Stage(Vec<ListedFile>),
    /// Takes files out of the next commit. The files themselves stay as they are.
    Unstage(Vec<ListedFile>),
    /// Makes files as they were when they were staged or committed last. New files go to the trash.
    Discard(Vec<ListedFile>),
    /// Commits what is staged, together with these files.
    Commit {
        message: String,
        with: Vec<ListedFile>,
    },
    /// Asks the other side what is new there.
    Fetch,
    /// The same, and puts it together with what is here.
    Pull,
    /// Sends the commits. The other side gets the branch when it does not have it.
    Push,
}

impl Order {
    /// Whether it matters what is in the files.
    fn needs_files(&self) -> bool {
        !matches!(self, Self::Unstage(_) | Self::Fetch | Self::Push)
    }
}

/// Does it, with everything the user has typed so far. The error is for the user.
pub async fn carry_out(
    order: Order,
    repository: &Path,
    project: &Project,
    documents: &Documents,
) -> Result<(), String> {
    if order.needs_files() {
        documents.settle(repository).await?;
    }
    let Order::Discard(files) = order else {
        return project.git().run(repository, order).await;
    };
    // Git does not have the new ones, so it could not bring them back.
    let is_new = |file: &ListedFile| file.list == List::New;
    let (new, known): (Vec<_>, Vec<_>) = files.into_iter().partition(is_new);
    for file in new {
        project.files().trash(repository.join(file.path)).await?;
    }
    if known.is_empty() {
        return Ok(());
    }
    project.git().run(repository, Order::Discard(known)).await
}
