//! Merging, rebasing, and solving what does not fit.

use super::*;

const OLD: &str = "one\nsame\ntwo\nthree\nfour\nfive\n";

/// The branches `main` and `side` have changed the same line of `a.txt`, and each another one. On `side`, `gone.txt` is deleted,
/// and `picture` is another one.
fn sides() -> (TempDir, PathBuf, GitProgram) {
    let (keeps, folder) = empty();
    make(&folder);
    git(&folder, "config user.name a");
    git(&folder, "config user.email a@a");
    let write = |name: &str, text: &str| fs::write(folder.join(name), text).unwrap();
    let commit = || {
        git(&folder, "add -A");
        git(&folder, "commit -q -m more");
    };
    write("a.txt", OLD);
    write("gone.txt", "old\n");
    write("picture", "\0old");
    commit();
    git(&folder, "checkout -q -b side");
    write("a.txt", "one\nsame\nTHEIRS\nthree\nfour\nfive theirs\n");
    fs::remove_file(folder.join("gone.txt")).unwrap();
    write("picture", "\0theirs");
    commit();
    git(&folder, "checkout -q main");
    write("a.txt", "one yours\nsame\nYOURS\nthree\nfour\nfive\n");
    write("gone.txt", "yours\n");
    write("picture", "\0yours");
    commit();
    let program = GitProgram::new(None, Threads::current());
    (keeps, folder, program)
}

fn text(folder: &Path, name: &str) -> String {
    fs::read_to_string(folder.join(name)).unwrap()
}

async fn solve(program: &GitProgram, folder: &Path, path: &str, solution: Solution) {
    let path = path.into();
    let solve = Order::Solve { path, solution };
    program.run(folder, solve).await.unwrap();
}

#[tokio::test]
async fn a_merge_is_solved_file_by_file_and_finished() {
    let (_keeps, folder, program) = sides();
    let why = program.run(&folder, Order::Merge("side".into())).await;
    assert!(why.unwrap_err().starts_with("Some files could not"));
    let standing = program.look(&folder).await.unwrap();
    assert_eq!(standing.unfinished, Some(Unfinished::Merge));
    assert_eq!(standing.conflicts, 3);
    // Going away now would lose the merge.
    let away = Branch {
        name: "side".into(),
        is_here: true,
        has_more: true,
    };
    let away = Order::Switch(away);
    program.run(&folder, away).await.unwrap_err();
    program.run(&folder, Order::Finish).await.unwrap_err();
    solve_all(&program, &folder).await;
    program.run(&folder, Order::Finish).await.unwrap();
    let standing = program.look(&folder).await.unwrap();
    assert_eq!((standing.unfinished, standing.changed), (None, 0));
    assert_eq!(text(&folder, "a.txt"), "both\n");
    assert_eq!(text(&folder, "picture"), "\0yours");
    assert!(!folder.join("gone.txt").exists());
}

/// Takes the text of both, deletes what they have deleted, and keeps the own picture.
async fn solve_all(program: &GitProgram, folder: &Path) {
    let conflict = program.conflict(folder, "a.txt").await.unwrap().unwrap();
    assert_eq!(
        (&*conflict.yours.name, &*conflict.theirs.name),
        ("main", "side")
    );
    assert!(!conflict.is_edited);
    let parts = [
        Part::Fits("one yours\nsame\n".into()),
        Part::Differs {
            yours: "YOURS\n".into(),
            theirs: "THEIRS\n".into(),
        },
        Part::Fits("three\nfour\nfive theirs\n".into()),
    ];
    assert_eq!(conflict.parts.unwrap(), parts);
    solve(program, folder, "a.txt", Solution::Text("both\n".into())).await;
    assert_eq!(program.conflict(folder, "a.txt").await, Ok(None));

    let gone = program.conflict(folder, "gone.txt").await.unwrap().unwrap();
    assert!(gone.yours.has_file && !gone.theirs.has_file && gone.parts.is_none());
    solve(program, folder, "gone.txt", Solution::Theirs).await;
    let picture = program.conflict(folder, "picture").await.unwrap().unwrap();
    assert!(picture.parts.is_none() && picture.theirs.has_file);
    solve(program, folder, "picture", Solution::Yours).await;
}

#[tokio::test]
async fn in_a_rebase_yours_is_still_yours() {
    let (_keeps, folder, program) = sides();
    program
        .run(&folder, Order::Rebase("side".into()))
        .await
        .unwrap_err();
    let standing = program.look(&folder).await.unwrap();
    assert_eq!(standing.unfinished, Some(Unfinished::Rebase));
    let conflict = program.conflict(&folder, "a.txt").await.unwrap().unwrap();
    assert_eq!(
        (&*conflict.yours.name, &*conflict.theirs.name),
        ("main", "side")
    );
    let differs = conflict.parts.unwrap().remove(1);
    assert!(matches!(differs, Part::Differs { yours, .. } if yours == "YOURS\n"));
    solve(&program, &folder, "a.txt", Solution::Yours).await;
    solve(&program, &folder, "gone.txt", Solution::Yours).await;
    solve(&program, &folder, "picture", Solution::Theirs).await;
    program.run(&folder, Order::Finish).await.unwrap();
    let standing = program.look(&folder).await.unwrap();
    assert_eq!((standing.unfinished, standing.head.label()), (None, "main"));
    assert!(text(&folder, "a.txt").contains("YOURS"));
    assert_eq!(text(&folder, "gone.txt"), "yours\n");
    assert_eq!(text(&folder, "picture"), "\0theirs");
}

#[tokio::test]
async fn giving_up_brings_everything_back() {
    let (_keeps, folder, program) = sides();
    git(&folder, "branch before");
    fs::write(folder.join("new.txt"), "not committed").unwrap();
    for order in [Order::Merge("side".into()), Order::Rebase("side".into())] {
        program.run(&folder, order).await.unwrap_err();
        program.run(&folder, Order::GiveUp).await.unwrap();
        let standing = program.look(&folder).await.unwrap();
        assert_eq!((standing.unfinished, standing.changed), (None, 1));
        assert!(text(&folder, "a.txt").contains("YOURS"));
    }
}

#[tokio::test]
async fn a_step_that_changes_nothing_any_more_is_left_out() {
    let (_keeps, folder, program) = sides();
    for begin in ["cherry-pick side", "revert HEAD~1"] {
        // These were begun in a terminal.
        let mut arguments = begin.split(' ');
        let command = arguments.next().unwrap();
        let begun = std::process::Command::new("git")
            .current_dir(&folder)
            .args(
                [command, "--no-edit"]
                    .iter()
                    .take(1 + usize::from(command == "revert")),
            )
            .args(arguments)
            .output()
            .unwrap();
        assert!(!begun.status.success(), "{begun:?}");
        let standing = program.look(&folder).await.unwrap();
        assert_eq!(standing.unfinished.unwrap().name(), command);
        for file in standing.files.iter() {
            if file.list == List::Conflicts {
                solve(&program, &folder, &file.path, Solution::Yours).await;
            }
        }
        let left = program.look(&folder).await.unwrap();
        for file in left.files.iter() {
            git(&folder, &format!("checkout -q HEAD -- {}", file.path));
        }
        program.run(&folder, Order::Finish).await.unwrap();
        let standing = program.look(&folder).await.unwrap();
        assert_eq!(standing.unfinished, None);
    }
}

#[tokio::test]
async fn lines_of_windows_stay_and_a_file_of_both_is_compared() {
    let (_keeps, folder, program) = sides();
    git(&folder, "checkout -q side");
    fs::write(folder.join("both.txt"), "one\r\ntheirs\r\nthree\r\n").unwrap();
    git(&folder, "add .");
    git(&folder, "commit -q -m both");
    git(&folder, "checkout -q main");
    fs::write(folder.join("both.txt"), "one\r\nyours\r\nthree\r\n").unwrap();
    git(&folder, "add .");
    git(&folder, "commit -q -m both");
    program
        .run(&folder, Order::Merge("side".into()))
        .await
        .unwrap_err();
    let conflict = program
        .conflict(&folder, "both.txt")
        .await
        .unwrap()
        .unwrap();
    let parts = conflict.parts.unwrap();
    assert_eq!(parts.len(), 3, "only what is not the same: {parts:?}");
    let solution = Solution::Text("one\nnew\n".into());
    solve(&program, &folder, "both.txt", solution).await;
    assert_eq!(text(&folder, "both.txt"), "one\r\nnew\r\n");
}
