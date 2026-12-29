//! What the user can have done with a repository.

use std::path::Path;

use crate::{files::Documents, projects::Project};

use super::{Branch, List, ListedFile, Solution, Undone};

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
    /// Goes to a branch. What is not committed waits on the old one until the user comes back.
    Switch(Branch),
    /// Makes a branch here, and goes to it. What is not committed comes along.
    Create(String),
    /// Deletes a branch that is here, whether or not its commits are anywhere else.
    Delete(String),
    /// Puts another branch into the current one.
    Merge(String),
    /// Puts the commits of the current branch on top of another one.
    Rebase(String),
    /// Ends the conflict in a file.
    Solve { path: String, solution: Solution },
    /// Makes a commit that does the opposite of this one.
    Revert(String),
    /// Goes back to a commit. Those after it leave the branch.
    Reset { commit: String, undone: Undone },
    /// Goes on with what is unfinished, when all conflicts are solved.
    Finish,
    /// Makes everything as it was before that.
    GiveUp,
}

impl Order {
    /// Whether it matters what is in the files.
    fn needs_files(&self) -> bool {
        !matches!(
            self,
            Self::Unstage(_) | Self::Fetch | Self::Push | Self::Create(_) | Self::Delete(_)
        )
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
