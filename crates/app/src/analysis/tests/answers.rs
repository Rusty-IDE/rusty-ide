//! What the agent reads. The repositories are those of the other tests.

use rusty_core::{
    analysis::ProjectAnalysis as _,
    protocol::{Entry, WorkspacePath},
    tools::{ChangedBy, ChangedFile, Since},
};
use serde_json::json;

use crate::tests::Turn;

use super::{super::answers::Answers, *};

const GOOD: &str = "export function price(a: number) {\n  return a;\n}\n";

/// Too many things inside of each other.
const DEEP: &str = "export function price(a: number) {\n  for (;;) { for (;;) { for (;;) { if (a) { while (a) { if (a > 2) { if (a > 3) { if (a > 4) { if (a > 5) { return 1; } } } } } } } } }\n  return 2;\n}\n";

const RULES: &str = r#"{ "version": 1, "rules": [
  { "id": "no-console", "kind": "pattern", "regex": "console\\.log", "applies": ["src/**"], "severity": "warn", "message": "Use the log." }
] }"#;

fn answers(project: &Project) -> Answers {
    Answers {
        code: project.code().clone(),
        git: project.git().clone(),
    }
}

fn path(path: &str) -> WorkspacePath {
    WorkspacePath::new(path).unwrap()
}

fn has(text: &str, parts: &[&str]) {
    for part in parts {
        assert!(text.contains(part), "{part} is not in:\n{text}");
    }
}

/// The project with the answers about it.
async fn asked() -> (TempDir, PathBuf, Bench, Answers) {
    let (folder, path, bench, project) = workspace().await;
    until(&project, |all| all.len() == 2).await;
    let answers = answers(&project);
    (folder, path, bench, answers)
}

#[tokio::test]
async fn it_says_what_a_file_is() {
    let (_folder, root, _bench, answers) = asked().await;
    let text = answers.context(&[path("one/src/price.ts")]).await.unwrap();
    has(
        &text,
        &[
            "one/src/price.ts (3 lines of code)",
            "- Defines: price 1-3",
            "- Used by: 2 files: one/src/{price.test.ts, shop.ts}",
            "- Tests: one/src/price.test.ts",
            "- History: 1 commit, 100% by a",
            "- Code health: ",
        ],
    );

    // It does not wait for the process in the background.
    fs::write(
        root.join("one/src/new.ts"),
        "import { price } from './price';\nprice(2);\n",
    )
    .unwrap();
    let text = answers.context(&[path("one/src/price.ts")]).await.unwrap();
    has(
        &text,
        &["3 files: one/src/{new.ts, price.test.ts, shop.ts}"],
    );
}

#[tokio::test]
async fn it_says_what_a_folder_and_the_whole_project_are() {
    let (_folder, _, _bench, answers) = asked().await;
    let text = answers.context(&[path("one/src")]).await.unwrap();
    has(
        &text,
        &[
            "one/src/ (3 files: 3 .ts; 1 of them tests), code health ",
            "- Files: price.ts (used by 2), price.test.ts, shop.ts",
        ],
    );
    let text = answers.context(&[]).await.unwrap();
    has(
        &text,
        &[
            "These are 2 repositories, each with a history of its own: group/two, one.",
            "\none/ (3 files",
            "\ngroup/two/ (3 files",
            "- Folders: src/ (3 files)",
        ],
    );
    assert!(
        !text.contains("copy"),
        "a worktree is no other code: {text}"
    );
    // Who asks about it means it.
    let text = answers.context(&[path("copy/src/shop.ts")]).await.unwrap();
    has(&text, &["- Uses: copy/src/price.ts"]);
}

#[tokio::test]
async fn it_says_when_a_path_is_not_known() {
    let (_folder, _, _bench, answers) = asked().await;
    let asked = ["one/src/missing.ts", "one/package.json", "elsewhere/a.ts"].map(path);
    let text = answers.context(&asked).await.unwrap();
    has(
        &text,
        &[
            "one/src/missing.ts does not exist.",
            "one/package.json is no code that can be analysed. Read it instead.",
            "elsewhere/a.ts is in no Git repository.",
        ],
    );
}

#[tokio::test]
async fn it_says_what_a_change_can_break() {
    let (_folder, _, _bench, answers) = asked().await;
    let asked = ["one/src/price.ts", "one/src/missing.ts"].map(path);
    let text = answers.impact(&asked).await.unwrap();
    has(
        &text,
        &[
            "A change of one/src/price.ts",
            "- Can break directly: 1 file: one/src/shop.ts",
            "- Can break through those: nothing that is known",
            "- Tests to run: one/src/price.test.ts",
            "uses in other repositories of the project",
            "one/src/missing.ts does not exist.",
        ],
    );
}

#[tokio::test]
async fn it_compares_a_file_with_the_last_commit() {
    let (_folder, root, _bench, answers) = asked().await;
    let shop = [path("one/src/shop.ts")];
    let text = answers.health(&shop).await.unwrap();
    has(
        &text,
        &[
            "the same as at the last commit",
            "\n- Lines ",
            "How to improve:",
        ],
    );

    let better = "import { price } from './price';\nexport const shop = price;\n";
    fs::write(root.join("one/src/shop.ts"), better).unwrap();
    let text = answers.health(&shop).await.unwrap();
    has(
        &text,
        &["better than at the last commit, when it was ", "- Solved: "],
    );

    fs::write(root.join("one/src/new.ts"), GOOD).unwrap();
    let text = answers.health(&[path("one/src/new.ts")]).await.unwrap();
    has(&text, &["new since the last commit"]);
}

#[tokio::test]
async fn it_says_whether_a_score_is_reached() {
    let (_folder, _, _bench, answers) = asked().await;
    let one = [path("one")];
    let text = answers.reached(&one, 10.).await.unwrap();
    has(
        &text,
        &[
            " of 2 files below 10",
            "- Not counted: 1 test file",
            "worst first:\n- one/src/shop.ts: ",
        ],
    );
    let text = answers.reached(&one, 1.).await.unwrap();
    has(&text, &["one: none of 2 files is below 1"]);
}

fn change(at: &str, before: Option<&str>, after: &str) -> ChangedFile {
    let bytes = |text: &str| text.as_bytes().to_vec();
    ChangedFile {
        before: before.map(bytes),
        after: Some(bytes(after)),
        path: path(at),
        by: ChangedBy::Tool,
        since: Since::Nothing,
    }
}

#[tokio::test]
async fn it_says_what_a_change_made_worse() {
    let (_folder, root, _bench, answers) = asked().await;
    let deep = DEEP.repeat(4);
    let file = root.join("one/src/price.ts");
    fs::write(&file, &deep).unwrap();
    let worse = [change("one/src/price.ts", Some(GOOD), &deep)];
    let text = answers.made_worse(&worse).await.unwrap().unwrap();
    has(
        &text,
        &[
            "one/src/price.ts\n- Code health: ",
            "it was ",
            "How to improve:",
        ],
    );

    // It was like this before, and a comment does not make it worse.
    let same = [change(
        "one/src/price.ts",
        Some(&deep),
        &format!("// a\n{deep}"),
    )];
    assert_eq!(answers.made_worse(&same).await.unwrap(), None);
    let outside = [change("a.ts", None, &deep)];
    assert_eq!(answers.made_worse(&outside).await.unwrap(), None);
}

#[tokio::test]
async fn a_change_has_to_follow_the_rules_of_the_project() {
    let (_folder, root, _bench, answers) = asked().await;
    let rules = root.join("one/.rusty/guidelines");
    fs::create_dir_all(&rules).unwrap();
    fs::write(rules.join("rules.json"), RULES).unwrap();
    fs::write(rules.join("style.md"), "# Style\n\nShort names.\n").unwrap();

    let old = "console.log(1);\n";
    let breaks = [change(
        "one/src/price.ts",
        Some(old),
        "console.log(1);\nconsole.log(2);\n",
    )];
    let text = answers.made_worse(&breaks).await.unwrap().unwrap();
    has(&text, &["Rule no-console: ", "Lines: 2."]);
    let keeps = [change(
        "one/src/price.ts",
        Some(old),
        "console.log(1);\nlet a = 1;\n",
    )];
    assert_eq!(answers.made_worse(&keeps).await.unwrap(), None);
    let text = answers.context(&[path("one/src/price.ts")]).await.unwrap();
    has(
        &text,
        &["- Rules for it: Read one/.rusty/guidelines/style.md."],
    );

    fs::write(rules.join("rules.json"), "{").unwrap();
    let text = answers.health(&[path("one")]).await.unwrap();
    has(
        &text,
        &["- The rules in .rusty/guidelines: could not be read"],
    );
}

#[tokio::test]
async fn an_agent_that_makes_code_worse_is_told_once() {
    let deep = DEEP.repeat(4);
    let edits =
        json!({ "changes": [{ "kind": "create", "path": "one/src/deep.ts", "text": deep }] });
    let asks = json!({ "paths": ["one/src/price.ts"] });
    let mut bench = bench(vec![
        Turn::Call("repo_context", asks),
        Turn::Call("apply_changes", edits),
        Turn::Say("done"),
        Turn::Say("it has to be like this"),
    ])
    .await;
    shop(&bench.project.folder().join("one"));
    let mut known = bench.project.repositories().changes();
    let found = timeout(
        Duration::from_secs(10),
        known.wait_for(|all| !all.is_empty()),
    );
    assert!(found.await.is_ok_and(|found| found.is_ok()));
    bench.say("go");
    let (_, entries) = bench.ends().await;
    let replies = entries
        .iter()
        .filter(|saved| matches!(saved.entry, Entry::Reply(_)));
    assert_eq!(replies.count(), 4);
    let bodies = bench.provider.bodies.lock().unwrap();
    has(&bodies[1].to_string(), &["Used by: 2 files"]);
    has(&bodies[3].to_string(), &["Code health: ", "a new file"]);
}
