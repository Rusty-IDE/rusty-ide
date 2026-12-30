use std::{
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};

use tempfile::TempDir;

use super::*;
use crate::git::{
    tests::made::{empty, git, make},
    GitProgram,
};

const TASKS: &str = "# Tasks\r\n\r\n## Phase 1: Store\r\n\r\n- [x] **T1** Add `Album`. R1 (C1–C3)\r\n  In the model.\r\n  \
                     Check: `make test`\r\n- [ ] **T2** Show it. R1 (C1)\r\n";

fn specs() -> Specs {
    let threads = Threads::current();
    Specs::new(Arc::new(GitProgram::new(None, threads.clone())), threads)
}

/// A repository with one commit.
fn repository() -> (TempDir, PathBuf) {
    let (folder, path) = empty();
    make(&path);
    (folder, path)
}

fn put(folder: &Path, file: &str, text: &str) -> PathBuf {
    let file = folder.join(file);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(&file, text).unwrap();
    file
}

fn new(title: &str) -> NewChange {
    NewChange {
        title: title.into(),
        why: "People lose photos.".into(),
        on_branch: false,
    }
}

fn names(entry: &Entry) -> Vec<&str> {
    let names = entry.documents.iter().map(|one| &one.name[..]);
    names.collect()
}

#[tokio::test]
async fn everything_is_read_in_a_useful_order() {
    let (_keep, path) = repository();
    let change =
        "---\nid: \"0003\"\ntitle: Photo albums\nstatus: building\nbranch: spec/x\n---\n# Other\n";
    put(&path, "specs/project.md", "# Mine\n");
    put(&path, "specs/README.md", "# Specs\n");
    put(&path, "specs/changes/0003-albums/change.md", change);
    put(&path, "specs/changes/0003-albums/notes.md", "");
    put(&path, "specs/changes/0003-albums/tasks.md", TASKS);
    put(&path, "specs/changes/0003-albums/spec.md", "# Albums\n");
    put(&path, "specs/changes/empty/tasks/T1.md", "");
    put(&path, "specs/capabilities/photos/spec.md", "# Photos\n");
    put(&path, "specs/archive/2026-01-01-0001-a/spec.md", "");
    put(&path, "specs/archive/2026-02-01-0002-b/spec.md", "");
    let entries = specs().read(path).await.unwrap();
    let titles: Vec<_> = entries.iter().map(|one| &one.title[..]).collect();
    let over = ["2026-02-01-0002-b", "2026-01-01-0001-a"];
    let expected = ["Project", "Photo albums", "Photos", over[0], over[1]];
    assert_eq!(titles, expected);
    assert_eq!(names(&entries[0]), ["project"]);
    assert_eq!(names(&entries[1]), ["spec", "tasks", "change", "notes"]);
    let expected = Change {
        status: Status::Building,
        branch: Some("spec/x".into()),
        tasks: 2,
        done: 1,
    };
    assert_eq!(entries[1].change(), Some(&expected));
    let head = specs().text(entries[1].documents[2].file.clone()).await;
    assert_eq!(head.unwrap(), "# Other\n");
}

#[tokio::test]
async fn a_task_is_ticked_and_the_rest_of_the_file_stays() {
    let (_keep, path) = empty();
    let file = put(&path, "tasks.md", TASKS);
    let tasks = Task::read(TASKS);
    assert_eq!(tasks[0].phase, "Phase 1: Store");
    assert_eq!(tasks[0].title(), "T1 Add Album. R1 (C1–C3)");
    assert_eq!(tasks[0].about, "In the model.  \nCheck: `make test`  \n");
    specs().tick(file.clone(), tasks[1].clone()).await.unwrap();
    let ticked = fs::read_to_string(&file).unwrap();
    assert_eq!(ticked, TASKS.replace("- [ ]", "- [x]"));
    // It is done already, so this is not the task the user saw.
    let again = specs().tick(file.clone(), tasks[1].clone()).await;
    assert!(again.unwrap_err().contains("changed meanwhile"));
    let done = Task::read(&ticked).remove(0);
    specs().tick(file.clone(), done).await.unwrap();
    let open = Task::read(&fs::read_to_string(&file).unwrap());
    assert_eq!(open.iter().filter(|task| task.is_done).count(), 1);
}

#[tokio::test]
async fn a_change_begins_on_its_own_branch() {
    let (_keep, path) = repository();
    put(&path, "specs/changes/0003-albums/spec.md", "");
    put(&path, "specs/archive/2026-01-01-0011-old/spec.md", "");
    let mut new = new("Rotate  photos!");
    new.on_branch = true;
    let folder = specs().begin(path.clone(), new).await.unwrap();
    assert_eq!(folder, path.join("specs/changes/0012-rotate-photos"));
    let head = fs::read_to_string(path.join(".git/HEAD")).unwrap();
    assert!(head.contains("refs/heads/spec/0012-rotate-photos"));
    let entries = specs().read(path.clone()).await.unwrap();
    let change = entries.iter().find(|one| one.folder == folder).unwrap();
    assert_eq!(change.title, "Rotate photos!");
    assert_eq!(names(change), ["spec", "change"]);
    let branch = change.change().unwrap().branch.as_deref();
    assert_eq!(branch, Some("spec/0012-rotate-photos"));
    assert_eq!(Step::next(change), Some(Step::Write));
    let spec = fs::read_to_string(folder.join("spec.md")).unwrap();
    assert!(spec.contains("People lose photos."));
    assert!(path.join("specs/project.md").exists());
    git(&path, "status");
}

#[tokio::test]
async fn a_change_without_a_branch_or_a_title() {
    let (_keep, path) = repository();
    let nameless = specs().begin(path.clone(), new("?!")).await;
    assert!(nameless.unwrap_err().contains("name"));
    assert!(!Specs::has_some(&path));
    let specs = specs();
    let folder = specs.begin(path, new("One")).await.unwrap();
    let change = fs::read_to_string(folder.join("change.md")).unwrap();
    assert!(!change.contains("branch"), "{change}");
}

#[tokio::test]
async fn specs_are_found_where_a_project_keeps_them() {
    let (_keep, path) = empty();
    // Only repositories are in here, so nothing new is put beside them.
    let around = path.join(".rusty/specs");
    assert_eq!(place::specs_of(&path), around);
    // This folder is for something else.
    put(&path, "specs/api.yaml", "");
    assert_eq!(place::specs_of(&path), around);
    make(&path.join("api"));
    let inside = path.join("api");
    assert_eq!(place::specs_of(&inside), inside.join("specs"));
    put(&inside, ".rusty/specs/project.md", "");
    assert_eq!(place::specs_of(&inside), inside.join(".rusty/specs"));
    put(&inside, ".rusty/specs.json", r#"{"root": "docs/specs"}"#);
    assert_eq!(place::specs_of(&inside), inside.join("docs/specs"));
    put(&inside, ".rusty/specs.json", r#"{"root": "../elsewhere"}"#);
    assert_eq!(place::specs_of(&inside), inside.join(".rusty/specs"));
}

#[tokio::test]
async fn a_step_waits_for_what_it_needs() {
    let (_keep, path) = repository();
    let folder = specs().begin(path.clone(), new("One")).await;
    let folder = folder.unwrap();
    let change = |status: &str| {
        put(
            &folder,
            "change.md",
            &format!("---\nstatus: {status}\n---\n"),
        );
        let entries = read::entries(&path.join("specs")).unwrap();
        entries
            .into_iter()
            .find(|one| one.folder == folder)
            .unwrap()
    };
    let draft = change("draft");
    assert_eq!(Step::Design.why_not(&draft), None);
    assert!(Step::Build.why_not(&draft).is_some());
    put(&folder, "tasks.md", TASKS);
    let planned = change("Planned");
    assert_eq!(Step::Build.why_not(&planned), None);
    let next = ["specified", "planned", "done", "archived", "whatever"];
    let next = next.map(|status| Step::next(&change(status)));
    let [design, build, archive] = [Step::Design, Step::Build, Step::Archive].map(Some);
    assert_eq!(next, [design, build, archive, None, Some(Step::Write)]);
    assert!(Step::Build
        .message("specs/changes/0001-one")
        .starts_with("/goal "));
}
