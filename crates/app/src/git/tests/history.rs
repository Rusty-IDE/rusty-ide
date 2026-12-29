//! Commits, and going back.

use super::*;

/// The commits `first`, `second` and `third`. The last two each add a line to `a.txt`.
fn three() -> (TempDir, PathBuf, GitProgram) {
    let (keeps, folder) = empty();
    make(&folder);
    git(&folder, "config user.name a");
    git(&folder, "config user.email a@a");
    for (text, name) in [("one\ntwo\n", "second"), ("one\ntwo\nthree\n", "third")] {
        fs::write(folder.join("a.txt"), text).unwrap();
        git(&folder, &format!("commit -q -a -m {name}"));
    }
    let program = GitProgram::new(None, Threads::current());
    (keeps, folder, program)
}

fn text(folder: &Path) -> String {
    fs::read_to_string(folder.join("a.txt")).unwrap()
}

impl GitProgram {
    async fn titles(&self, folder: &Path) -> Vec<String> {
        let commits = self.commits(folder, None, 100).await.unwrap();
        commits.iter().map(|one| one.title().into()).collect()
    }

    /// Goes back to the commit that is so many before the last one.
    async fn back(&self, folder: &Path, count: usize, undone: Undone) -> Result<(), String> {
        let commits = self.commits(folder, None, 100).await.unwrap();
        let commit = commits[count].id.clone();
        self.run(folder, Order::Reset { commit, undone }).await
    }
}

#[tokio::test]
async fn commits_are_listed_with_what_is_there() {
    let (_keeps, folder, program) = three();
    git(&folder, "tag v1");
    git(&folder, "branch other HEAD~1");
    git(&folder, "clone -q --bare . ../there");
    git(&folder, "remote add origin ../there");
    git(&folder, "commit -q --allow-empty -m body -m more");
    git(&folder, "push -q origin HEAD~1:main");
    let commits = program.commits(&folder, None, 3).await.unwrap();
    let titles: Vec<_> = commits.iter().map(Commit::title).collect();
    assert_eq!(titles, ["body", "third", "second"]);
    assert_eq!(commits[0].message, "body\n\nmore");
    assert_eq!(commits[0].author, "a");
    assert_eq!(commits[1].names, ["v1", "origin/main"]);
    let only_here: Vec<_> = commits.iter().map(|one| one.is_only_here).collect();
    assert_eq!(only_here, [true, false, false]);
    let other = program.commits(&folder, Some("other"), 100).await.unwrap();
    assert_eq!(other[0].title(), "second");
    fs::remove_dir_all(folder.join("../there")).unwrap();
}

#[tokio::test]
async fn the_lines_of_every_kind_of_commit_are_shown() {
    let (_keeps, folder, program) = three();
    git(&folder, "checkout -q -b side HEAD~1");
    fs::write(folder.join("b.txt"), "b\n").unwrap();
    git(&folder, "add .");
    git(&folder, "commit -q -m side");
    git(&folder, "checkout -q main");
    git(&folder, "merge -q --no-edit side");
    let commits = program.commits(&folder, None, 100).await.unwrap();
    let merge = program.commit(&folder, &commits[0].id).await.unwrap();
    assert!(
        merge.contains("+b\n") && !merge.contains("three"),
        "{merge}"
    );
    let first = &commits.last().unwrap().id;
    let first = program.commit(&folder, first).await.unwrap();
    assert!(first.contains("+one\n"), "{first}");

    // Also a merge can be made undone.
    let revert = Order::Revert(commits[0].id.clone());
    program.run(&folder, revert).await.unwrap();
    assert!(!folder.join("b.txt").exists());
    assert!(text(&folder).contains("three"));
}

#[tokio::test]
async fn a_revert_is_a_new_commit_and_can_end_with_conflicts() {
    let (_keeps, folder, program) = three();
    let commits = program.commits(&folder, None, 100).await.unwrap();
    let last = Order::Revert(commits[0].id.clone());
    program.run(&folder, last).await.unwrap();
    assert_eq!(text(&folder), "one\ntwo\n");
    assert_eq!(program.titles(&folder).await.len(), 4);
    program.back(&folder, 1, Undone::Dropped).await.unwrap();
    let middle = Order::Revert(commits[1].id.clone());
    program.run(&folder, middle).await.unwrap_err();
    let standing = program.look(&folder).await.unwrap();
    assert_eq!(standing.unfinished, Some(Unfinished::Revert));
    // First this has to be finished.
    program.back(&folder, 1, Undone::Dropped).await.unwrap_err();
}

#[tokio::test]
async fn going_back_keeps_the_changes_or_drops_them() {
    let (_keeps, folder, program) = three();
    program.back(&folder, 1, Undone::Kept).await.unwrap();
    assert_eq!(program.titles(&folder).await, ["second", "first"]);
    assert_eq!(text(&folder), "one\ntwo\nthree\n");
    let standing = program.look(&folder).await.unwrap();
    assert_eq!(standing.files[0].list, List::Staged);

    // The file has something that is not committed, so nothing happens.
    program.back(&folder, 1, Undone::Dropped).await.unwrap_err();
    assert_eq!(text(&folder), "one\ntwo\nthree\n");
    git(&folder, "commit -q -m third");
    fs::write(folder.join("new.txt"), "new\n").unwrap();
    program.back(&folder, 2, Undone::Dropped).await.unwrap();
    assert_eq!(text(&folder), "one\n");
    assert!(folder.join("new.txt").exists());
}
