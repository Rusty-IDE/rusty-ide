use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::Arc,
    time::Duration,
};

use tempfile::TempDir;
use tokio::time::timeout;

use crate::{
    processes::{Process as _, SignsOfLife},
    projects::{Place, Project, Projects as _},
    state::SharedState,
    tests::{bench, Bench},
};

use super::{status, *};

/// Runs Git as somebody without settings.
fn git(folder: &Path, arguments: &str) {
    let mut git = Command::new("git");
    git.current_dir(folder).args(arguments.split(' '));
    for (name, value) in [
        ("GIT_CONFIG_GLOBAL", "/dev/null"),
        ("GIT_CONFIG_SYSTEM", "/dev/null"),
        ("GIT_AUTHOR_NAME", "a"),
        ("GIT_AUTHOR_EMAIL", "a@a"),
        ("GIT_COMMITTER_NAME", "a"),
        ("GIT_COMMITTER_EMAIL", "a@a"),
    ] {
        git.env(name, value);
    }
    let output = git.output().unwrap();
    let is_conflict = arguments.starts_with("merge");
    assert!(output.status.success() || is_conflict, "{output:?}");
}

/// A repository with one commit, which has the file `a.txt`.
fn make(folder: &Path) {
    fs::create_dir_all(folder).unwrap();
    git(folder, "init -q -b main");
    fs::write(folder.join("a.txt"), "one\n").unwrap();
    git(folder, "add .");
    git(folder, "commit -q -m first");
}

/// The real path of an empty folder.
fn empty() -> (TempDir, PathBuf) {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().canonicalize().unwrap();
    (folder, path)
}

const EIGHT: [&str; 8] = [
    "api",
    "apps/admin",
    "apps/mobile/android",
    "apps/mobile/ios",
    "apps/web",
    "docs",
    "tools",
    "tools/ignored",
];

/// A folder with eight repositories, some of them in folders inside, and one in another one that ignores it.
fn workspace() -> (TempDir, PathBuf) {
    let (folder, path) = empty();
    for name in EIGHT {
        make(&path.join(name));
    }
    fs::write(path.join("tools/.gitignore"), "ignored/\n").unwrap();
    git(&path.join("tools"), "add .");
    git(&path.join("tools"), "commit -q -m second");
    (folder, path)
}

/// Opens the folder as a project. Its processes stop with the bench.
async fn open(folder: &Path) -> (Bench, Arc<Project>) {
    let bench = bench(vec![]).await;
    bench.projects.open(folder.into()).await.unwrap();
    let place = bench.projects.place().borrow().clone();
    match place {
        Place::Project(project) => (bench, project),
        _ => panic!("it is open"),
    }
}

/// Waits until the list is like this.
async fn until(project: &Project, is_so: impl Fn(&[Repository]) -> bool) {
    let mut list = project.repositories().changes();
    let news = timeout(Duration::from_secs(20), list.wait_for(|all| is_so(all))).await;
    let news = news.map(|news| news.is_ok());
    assert_eq!(news, Ok(true), "{:#?}", project.repositories().now());
}

/// How the repository in this folder is, when it is known.
fn how<'a>(all: &'a [Repository], folder: &Path) -> Option<&'a Standing> {
    let one = all.iter().find(|one| one.folder == folder)?;
    one.standing.as_ref()?.as_ref().ok()
}

fn names<'a>(all: &'a [Repository], project: &Path) -> Vec<&'a str> {
    let folders = all.iter().map(|one| one.folder.strip_prefix(project));
    let names = folders.map(|path| path.map_or("outside", |path| path.to_str().unwrap()));
    names.collect()
}

#[tokio::test]
async fn all_eight_are_found_at_once_with_their_branches() {
    let (_folder, path) = workspace();
    let (_bench, project) = open(&path).await;
    let is_clean =
        |standing: &Standing| standing.head == Head::Branch("main".into()) && standing.changed == 0;
    until(&project, |all| {
        EIGHT
            .iter()
            .all(|name| how(all, &path.join(name)).is_some_and(is_clean))
    })
    .await;
    let all = project.repositories().now();
    assert_eq!(names(&all, &path), EIGHT);
    let groups = grouped(&all, &path).into_iter();
    let groups: Vec<_> = groups.map(|(name, all)| (name, all.len())).collect();
    let expected = [("", 3), ("apps", 2), ("apps/mobile", 2), ("tools", 1)];
    assert_eq!(groups, expected.map(|(name, count)| (name.into(), count)));
}

#[tokio::test]
async fn every_one_is_kept_up_to_date_also_when_it_is_not_selected() {
    let (_folder, path) = workspace();
    let (bench, project) = open(&path).await;
    let ios = path.join("apps/mobile/ios");
    until(&project, |all| how(all, &ios).is_some()).await;
    let selected = Some(path.join("api"));
    let state = bench.accounts.state.changes();
    state
        .clone()
        .wait_for(|state| state.repository == selected)
        .await
        .unwrap();

    fs::write(ios.join("new.txt"), "new").unwrap();
    until(&project, |all| how(all, &ios).unwrap().changed == 1).await;
    // Only Git changes something here.
    git(&ios, "add .");
    git(&ios, "commit -q -m second");
    until(&project, |all| how(all, &ios).unwrap().changed == 0).await;
    git(&ios, "checkout -q -b other");
    until(&project, |all| {
        how(all, &ios).unwrap().head.label() == "other"
    })
    .await;
    git(&ios, "checkout -q --detach");
    let is_commit = |head: &Head| matches!(head, Head::Commit(name) if name.len() == 7);
    until(&project, |all| is_commit(&how(all, &ios).unwrap().head)).await;
    assert_eq!(state.borrow().repository, selected);
}

#[tokio::test]
async fn new_ones_appear_and_deleted_ones_are_gone() {
    let (_folder, path) = workspace();
    let (_elsewhere, elsewhere) = empty();
    make(&elsewhere.join("group/moved"));
    let (bench, project) = open(&path).await;
    until(&project, |all| all.len() == 8).await;
    make(&path.join("apps/new"));
    until(&project, |all| how(all, &path.join("apps/new")).is_some()).await;
    fs::rename(elsewhere.join("group"), path.join("group")).unwrap();
    until(&project, |all| {
        how(all, &path.join("group/moved")).is_some()
    })
    .await;

    // The selected one.
    fs::remove_dir_all(path.join("api")).unwrap();
    until(&project, |all| {
        all.iter().all(|one| one.folder != path.join("api"))
    })
    .await;
    let next = Some(path.join("apps/admin"));
    let mut state = bench.accounts.state.changes();
    let state = timeout(
        Duration::from_secs(5),
        state.wait_for(|state| state.repository == next),
    );
    assert!(state.await.unwrap().is_ok());
}

#[tokio::test]
async fn a_repository_around_and_worktrees_outside_are_followed_too() {
    let (_folder, path) = empty();
    let (main, worktree) = (path.join("main"), path.join("worktree"));
    make(&main);
    fs::create_dir(main.join("inside")).unwrap();
    let (_bench, project) = open(&main.join("inside")).await;
    until(&project, |all| how(all, &main).is_some()).await;
    git(&main, "worktree add -q -b side ../worktree");
    until(&project, |all| {
        how(all, &worktree).is_some_and(|how| how.head.label() == "side")
    })
    .await;
    fs::write(worktree.join("a.txt"), "two\n").unwrap();
    until(&project, |all| how(all, &worktree).unwrap().changed == 1).await;
    let all = project.repositories().now();
    let kinds: Vec<_> = all.iter().map(|one| one.kind).collect();
    assert_eq!(kinds, [Kind::Plain, Kind::Worktree]);
    assert_eq!(grouped(&all, project.folder())[0].0, "Outside this folder");
    git(&main, "worktree remove --force ../worktree");
    until(&project, |all| all.len() == 1).await;
}

#[tokio::test]
async fn git_tells_what_is_to_push_and_to_pull_and_what_does_not_fit() {
    let (_folder, path) = empty();
    let (here, there) = (path.join("here"), path.join("there"));
    make(&there);
    git(&path, "clone -q there here");
    fs::write(there.join("a.txt"), "theirs\n").unwrap();
    git(&there, "commit -q -a -m theirs");
    fs::write(here.join("a.txt"), "ours\n").unwrap();
    git(&here, "commit -q -a -m ours");
    git(&here, "fetch -q");
    let program = GitProgram::new(None);
    let standing = program.look(&here).await.unwrap();
    assert_eq!((standing.to_push, standing.to_pull), (1, 1));
    git(&here, "merge -q origin/main");
    let standing = program.look(&here).await.unwrap();
    assert_eq!((standing.conflicts, standing.changed), (1, 0));

    git(&there, "mv a.txt a_b.txt");
    fs::write(there.join("new file"), "").unwrap();
    assert_eq!(program.look(&there).await.unwrap().changed, 2);
    let nothing = path.join("nothing");
    fs::create_dir(&nothing).unwrap();
    let why = program.look(&nothing).await.unwrap_err();
    assert!(why.starts_with("not a git repository"), "{why}");
    let why = program.look(&path.join("gone")).await.unwrap_err();
    assert_eq!(why, "The folder is gone.");
}

#[tokio::test]
async fn a_missing_git_is_told() {
    let (_folder, path) = empty();
    let program = GitProgram::new(Some(path.clone().into()));
    for _ in 0..2 {
        let why = program.look(&path).await.unwrap_err();
        assert!(why.starts_with("Git is not installed"), "{why}");
    }
}

#[tokio::test]
async fn downloads_and_hidden_folders_are_left_out_and_the_pick_of_the_user_stays() {
    let (_folder, path) = empty();
    for name in ["one", "two", "node_modules/x", ".hidden"] {
        make(&path.join(name));
    }
    // Something that only looks like one.
    fs::create_dir_all(path.join("three/.git")).unwrap();
    let (_bench, project) = open(&path).await;
    let state = SharedState::default();
    state.change(|state| state.repository = Some(path.join("two")));
    let find = FindRepositories {
        project: project.clone(),
        state: state.clone(),
    };
    find.run(SignsOfLife::default()).await.unwrap();
    assert_eq!(names(&project.repositories().now(), &path), ["one", "two"]);
    assert_eq!(state.now().repository, Some(path.join("two")));
}

#[test]
fn an_answer_with_unknown_lines_is_understood() {
    let answer = b"# branch.oid (initial)\0# branch.head new/one\0# later 7\0x y\0? a\nb\0";
    let standing = status::read(answer);
    assert_eq!(standing.head.label(), "new/one");
    assert_eq!(standing.changed, 1);
}

#[tokio::test]
async fn a_submodule_is_told_apart() {
    let (_folder, path) = empty();
    make(&path.join("part"));
    make(&path.join("whole"));
    let whole = path.join("whole");
    git(
        &whole,
        "-c protocol.file.allow=always submodule --quiet add ../part",
    );
    let (_bench, project) = open(&whole).await;
    until(&project, |all| how(all, &whole.join("part")).is_some()).await;
    // At least the submodule and the file that names it.
    until(&project, |all| {
        how(all, &whole).is_some_and(|how| how.changed >= 2)
    })
    .await;
    let all = project.repositories().now();
    let kinds: Vec<_> = all.iter().map(|one| one.kind).collect();
    assert_eq!(kinds, [Kind::Plain, Kind::Submodule]);
}
