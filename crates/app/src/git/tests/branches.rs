//! Going from one branch to another.

use super::{orders::is, *};

/// A repository with the branches `main` and `other`.
fn two() -> (TempDir, PathBuf, GitProgram) {
    let (keeps, folder) = empty();
    make(&folder);
    git(&folder, "branch other");
    let program = GitProgram::new(None, Threads::current());
    (keeps, folder, program)
}

fn branch(name: &str) -> Branch {
    Branch {
        name: name.into(),
        is_here: true,
        has_more: false,
    }
}

impl GitProgram {
    async fn go(&self, folder: &Path, name: &str) -> Result<(), String> {
        self.run(folder, Order::Switch(branch(name))).await
    }

    async fn files(&self, folder: &Path) -> Vec<(List, String, Change)> {
        let standing = self.look(folder).await.unwrap();
        let files = standing.files.iter();
        files
            .map(|file| (file.list, file.path.clone(), file.change))
            .collect()
    }
}

#[tokio::test]
async fn what_is_not_committed_waits_on_its_branch() {
    let (_keeps, folder, program) = two();
    // Repositories inside, also one without a commit, stay where they are.
    make(&folder.join("inside"));
    fs::create_dir(folder.join("empty")).unwrap();
    git(&folder.join("empty"), "init -q");
    // So does what Rusty itself needs.
    fs::create_dir_all(folder.join(".rusty/chats")).unwrap();
    for name in [".rusty/.gitignore", ".rusty/chats/.gitignore"] {
        fs::write(folder.join(name), "chats\n*\n!/.gitignore\n").unwrap();
    }
    fs::write(folder.join(".rusty/chats/chats.db"), "open").unwrap();

    fs::write(folder.join("staged.txt"), "a").unwrap();
    git(&folder, "add staged.txt");
    fs::write(folder.join("a.txt"), "not committed\n").unwrap();
    fs::write(folder.join("new.txt"), "a").unwrap();
    let before = program.files(&folder).await;
    program.go(&folder, "other").await.unwrap();
    let ours = is(List::New, ".rusty/.gitignore", Change::Added);
    assert!(program
        .files(&folder)
        .await
        .iter()
        .all(|file| *file == ours));
    assert!(folder.join(".rusty/.gitignore").exists());
    assert!(folder.join(".rusty/chats/chats.db").exists());
    assert!(folder.join("inside/a.txt").exists());

    // The other branch has something of its own.
    fs::write(folder.join("new.txt"), "of other").unwrap();
    program.go(&folder, "main").await.unwrap();
    assert_eq!(program.files(&folder).await, before);
    program.go(&folder, "other").await.unwrap();
    let text = fs::read_to_string(folder.join("new.txt")).unwrap();
    assert_eq!(text, "of other");
}

#[tokio::test]
async fn nothing_is_lost_when_git_refuses() {
    let (_keeps, folder, program) = two();
    fs::write(folder.join("a.txt"), "not committed\n").unwrap();
    program.go(&folder, "missing").await.unwrap_err();
    let standing = program.look(&folder).await.unwrap();
    assert_eq!((standing.head.label(), standing.changed), ("main", 1));
}

#[tokio::test]
async fn branches_are_listed_made_and_deleted() {
    let (_keeps, folder, program) = two();
    fs::write(folder.join("a.txt"), "not committed\n").unwrap();
    let create = Order::Create("feature/new".into());
    program.run(&folder, create).await.unwrap();
    let standing = program.look(&folder).await.unwrap();
    // It came along.
    assert_eq!(
        (standing.head.label(), standing.changed),
        ("feature/new", 1)
    );
    git(&folder, "commit -q -a -m more");
    program.go(&folder, "main").await.unwrap();
    let branches = program.branches(&folder).await.unwrap();
    let has_more: Vec<_> = branches.iter().filter(|one| one.has_more).collect();
    assert_eq!(branches.len(), 3);
    assert_eq!(has_more.len(), 1);
    assert_eq!(has_more[0].name, "feature/new");
    let delete = Order::Delete("feature/new".into());
    program.run(&folder, delete).await.unwrap();
    assert_eq!(program.branches(&folder).await.unwrap().len(), 2);
    let wrong = Order::Create("two words".into());
    let why = program.run(&folder, wrong).await.unwrap_err();
    assert!(why.contains("not a valid branch name"), "{why}");
}

#[tokio::test]
async fn a_branch_of_the_other_side_gets_one_here() {
    let (_keeps, path) = empty();
    make(&path.join("there"));
    git(&path.join("there"), "branch their/work");
    git(&path, "clone -q there here");
    let here = path.join("here");
    let program = GitProgram::new(None, Threads::current());
    let branches = program.branches(&here).await.unwrap();
    let names: Vec<_> = branches.iter().map(|one| one.name.as_str()).collect();
    assert_eq!(names[0], "main");
    assert!(!names.contains(&"origin/HEAD"), "{names:?}");
    let theirs = branches.iter().find(|one| one.name == "origin/their/work");
    let switch = Order::Switch(theirs.unwrap().clone());
    for _ in 0..2 {
        program.run(&here, switch.clone()).await.unwrap();
        let standing = program.look(&here).await.unwrap();
        assert_eq!(standing.head.label(), "their/work");
        program.go(&here, "main").await.unwrap();
    }
}
