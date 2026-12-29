//! What the user has done with a repository.

use std::process::Command;

use super::*;

/// A project that is one repository, with a file in each list:
///
/// - `a.txt` is staged, and was changed again.
/// - `b.txt` is deleted.
/// - `*.txt` is new.
struct Work {
    bench: Bench,
    project: Arc<Project>,
    folder: PathBuf,
    _keeps: TempDir,
}

async fn work() -> Work {
    let (keeps, folder) = empty();
    make(&folder);
    git(&folder, "config user.name a");
    git(&folder, "config user.email a@a");
    fs::write(folder.join("b.txt"), "b\n").unwrap();
    git(&folder, "add .");
    git(&folder, "commit -q -m b");
    fs::write(folder.join("a.txt"), "one\ntwo\n").unwrap();
    git(&folder, "add .");
    fs::write(folder.join("a.txt"), "one\ntwo\nthree\n").unwrap();
    fs::remove_file(folder.join("b.txt")).unwrap();
    fs::write(folder.join("*.txt"), "new\n").unwrap();
    let (bench, project) = open(&folder).await;
    Work {
        bench,
        project,
        folder,
        _keeps: keeps,
    }
}

impl Work {
    async fn files(&self) -> Vec<ListedFile> {
        let standing = self.project.git().look(&self.folder).await.unwrap();
        // Rusty puts something into the project, too.
        let files = standing.files.iter();
        let files = files.filter(|file| !file.path.starts_with(".rusty/"));
        files.cloned().collect()
    }

    async fn shown(&self) -> Vec<(List, String, Change)> {
        let files = self.files().await.into_iter();
        files
            .map(|file| (file.list, file.path, file.change))
            .collect()
    }

    /// Those in a list, with this name.
    async fn find(&self, list: List, name: &str) -> Vec<ListedFile> {
        let files = self.files().await.into_iter();
        files
            .filter(|file| file.list == list && file.path == name)
            .collect()
    }

    async fn order(&self, order: Order) -> Result<(), String> {
        carry_out(order, &self.folder, &self.project, &self.bench.documents).await
    }

    fn text(&self, name: &str) -> String {
        fs::read_to_string(self.folder.join(name)).unwrap_or_default()
    }
}

pub fn is(list: List, path: &str, change: Change) -> (List, String, Change) {
    (list, path.into(), change)
}

#[tokio::test]
async fn files_are_listed_staged_and_taken_out_again() {
    let work = work().await;
    let begin = [
        is(List::Staged, "a.txt", Change::Edited),
        is(List::Changed, "a.txt", Change::Edited),
        is(List::Changed, "b.txt", Change::Deleted),
        is(List::New, "*.txt", Change::Added),
    ];
    assert_eq!(work.shown().await, begin);
    // Its name is only a name, so nothing else is staged.
    let star = work.find(List::New, "*.txt").await;
    work.order(Order::Stage(star)).await.unwrap();
    let deleted = work.find(List::Changed, "b.txt").await;
    work.order(Order::Stage(deleted)).await.unwrap();
    let staged = [
        is(List::Staged, "*.txt", Change::Added),
        is(List::Staged, "a.txt", Change::Edited),
        is(List::Staged, "b.txt", Change::Deleted),
        is(List::Changed, "a.txt", Change::Edited),
    ];
    assert_eq!(work.shown().await, staged);
    for name in ["*.txt", "b.txt"] {
        let file = work.find(List::Staged, name).await;
        work.order(Order::Unstage(file)).await.unwrap();
    }
    assert_eq!(work.shown().await, begin);
}

#[tokio::test]
async fn the_lines_of_each_list_are_shown() {
    let work = work().await;
    let git = work.project.git();
    let mut lines = Vec::new();
    for file in work.files().await {
        let patch = git.lines(&work.folder, &file).await.unwrap();
        let changed = patch.lines().skip_while(|line| !line.starts_with("@@"));
        let changed = changed.filter(|line| line.starts_with(['+', '-']));
        lines.push(changed.collect::<Vec<_>>().join(" "));
    }
    assert_eq!(lines, ["+two", "+three", "-b", "+new"]);
}

#[tokio::test]
async fn throwing_away_leaves_what_is_staged_and_other_files() {
    let work = work().await;
    let mut files = work.find(List::Changed, "a.txt").await;
    files.extend(work.find(List::New, "*.txt").await);
    work.order(Order::Discard(files)).await.unwrap();
    assert_eq!(work.text("a.txt"), "one\ntwo\n");
    assert!(!work.folder.join("*.txt").exists());
    let left = [
        is(List::Staged, "a.txt", Change::Edited),
        is(List::Changed, "b.txt", Change::Deleted),
    ];
    assert_eq!(work.shown().await, left);
}

#[tokio::test]
async fn what_is_typed_is_saved_before_it_is_committed() {
    let work = work().await;
    let editing = work.bench.documents.open(work.folder.join("a.txt"));
    let mut shown = editing.shown();
    drop(
        shown
            .wait_for(|shown| shown.text.contains("three"))
            .await
            .unwrap(),
    );
    editing.news();
    editing.edit("typed\n");
    let with = work.find(List::Changed, "a.txt").await;
    // Lines like the last one are part of the message.
    let message = "Title\n\n# more".to_owned();
    work.order(Order::Commit { message, with }).await.unwrap();
    let left = [
        is(List::Changed, "b.txt", Change::Deleted),
        is(List::New, "*.txt", Change::Added),
    ];
    assert_eq!(work.shown().await, left);
    let show = Command::new("git")
        .current_dir(&work.folder)
        .args(["show", "--format=%B", "HEAD"])
        .output()
        .unwrap();
    let show = String::from_utf8(show.stdout).unwrap();
    assert!(show.starts_with("Title\n\n# more\n"), "{show}");
    assert!(show.contains("+typed"), "{show}");
}

#[tokio::test]
async fn a_moved_file_goes_in_and_out_as_one() {
    let work = work().await;
    git(&work.folder, "reset -q --hard");
    git(&work.folder, "mv b.txt c.txt");
    let moved = work.find(List::Staged, "c.txt").await;
    assert_eq!(moved[0].before.as_deref(), Some("b.txt"));
    let lines = work.project.git().lines(&work.folder, &moved[0]).await;
    assert!(lines.unwrap().contains("rename from b.txt"));
    work.order(Order::Unstage(moved)).await.unwrap();
    assert!(work
        .files()
        .await
        .iter()
        .all(|file| file.list != List::Staged));
}

#[tokio::test]
async fn a_repository_inside_is_no_new_file() {
    let work = work().await;
    make(&work.folder.join("inside"));
    assert!(work.find(List::New, "inside/").await.is_empty());
    assert_eq!(work.files().await.len(), 4);
}

#[tokio::test]
async fn why_a_commit_is_refused_is_told() {
    let work = work().await;
    let hook = work.folder.join(".git/hooks/pre-commit");
    fs::create_dir_all(hook.parent().unwrap()).unwrap();
    fs::write(&hook, "#!/bin/sh\necho 'the check says no' >&2\nexit 1\n").unwrap();
    let made = Command::new("chmod").arg("+x").arg(&hook).status();
    assert!(made.unwrap().success());
    let commit = Order::Commit {
        message: "a".into(),
        with: Vec::new(),
    };
    let why = work.order(commit).await.unwrap_err();
    assert_eq!(why, "the check says no");
}

/// Two copies of a repository, and what they share.
fn copies() -> (TempDir, [PathBuf; 2]) {
    let (keeps, path) = empty();
    make(&path.join("first"));
    git(&path, "clone -q --bare first shared");
    git(&path, "clone -q shared here");
    git(&path, "clone -q shared there");
    let copies = ["here", "there"].map(|name| path.join(name));
    for copy in &copies {
        git(copy, "config user.name a");
        git(copy, "config user.email a@a");
    }
    (keeps, copies)
}

fn commit(folder: &Path, file: &str, text: &str) {
    fs::write(folder.join(file), text).unwrap();
    git(folder, "add .");
    git(folder, "commit -q -m more");
}

#[tokio::test]
async fn commits_go_to_the_other_side_and_come_from_there() {
    let (_keeps, [here, there]) = copies();
    let program = GitProgram::new(None, Threads::current());
    commit(&here, "here.txt", "");
    let before = program.look(&here).await.unwrap();
    assert!(before.ahead_behind_known);
    assert_eq!(before.to_push, 1);
    program.run(&here, Order::Push).await.unwrap();
    let after = program.look(&here).await.unwrap();
    assert!(after.ahead_behind_known);
    assert_eq!(after.to_push, 0);
    commit(&there, "there.txt", "");
    fs::write(there.join("a.txt"), "not committed\n").unwrap();
    program.run(&there, Order::Fetch).await.unwrap();
    let standing = program.look(&there).await.unwrap();
    assert_eq!((standing.to_push, standing.to_pull), (1, 1));
    let why = program.run(&there, Order::Push).await.unwrap_err();
    assert!(why.contains("rejected"), "{why}");
    // Both have commits, and there is something that is not committed.
    program.run(&there, Order::Pull).await.unwrap();
    assert!(there.join("here.txt").exists());
    let text = fs::read_to_string(there.join("a.txt")).unwrap();
    assert_eq!(text, "not committed\n");
    // The other side does not have this branch.
    git(&there, "checkout -q -b new");
    program.run(&there, Order::Push).await.unwrap();
    commit(&there, "more.txt", "");
    let standing = program.look(&there).await.unwrap();
    assert_eq!(standing.to_push, 1);
}

#[tokio::test]
async fn a_pull_that_does_not_fit_ends_with_conflicts() {
    let (_keeps, [here, there]) = copies();
    let program = GitProgram::new(None, Threads::current());
    commit(&here, "a.txt", "here\n");
    program.run(&here, Order::Push).await.unwrap();
    commit(&there, "a.txt", "there\n");
    let why = program.run(&there, Order::Pull).await.unwrap_err();
    assert!(why.starts_with("Some files could not be merged"), "{why}");
    let standing = program.look(&there).await.unwrap();
    assert_eq!(standing.conflicts, 1);
    let lines = program.lines(&there, &standing.files[0]).await.unwrap();
    assert!(lines.contains("+<<<<<<< HEAD"), "{lines}");
}
