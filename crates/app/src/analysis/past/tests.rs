use std::fs;

use tempfile::TempDir;

use crate::{
    analysis::tests::{open, shop, until},
    git::tests::made::{empty, git},
    processes::{Process as _, SignsOfLife},
    tests::Bench,
};

use super::{choose::choose, *};

const DEEP: &str = "export function price(a: number) {\n  for (;;) { for (;;) { if (a) { while (a) { if (a > 2) { if (a > 3) { if (a > 4) { return 1; } } } } } } }\n  return 2;\n}\n";
const GOOD: &str = "export function price(a: number) {\n  return a;\n}\n";

struct Opened {
    past: ScorePast,
    one: PathBuf,
    _bench: Bench,
    _folder: TempDir,
}

/// The repository `one`, whose `price.ts` gets worse and better again. The first commit has no code.
async fn opened() -> Opened {
    let (folder, path) = empty();
    let one = path.join("one");
    shop(&one);
    for (text, name) in [(DEEP, "worse"), (GOOD, "better")] {
        fs::write(one.join("src/price.ts"), text).unwrap();
        git(&one, &format!("commit -q -a -m {name}"));
    }
    let (bench, project) = open(&path).await;
    until(&project, |all| all.contains_key(&one)).await;
    let past = ScorePast {
        project,
        repository: one.clone(),
    };
    Opened {
        past,
        one,
        _bench: bench,
        _folder: folder,
    }
}

async fn score(past: &ScorePast) -> Arc<Past> {
    past.run(SignsOfLife::default()).await.unwrap();
    past.project.pasts().of(&past.repository).unwrap()
}

#[tokio::test]
async fn every_commit_gets_the_score_it_would_have_now() {
    let opened = opened().await;
    let past = score(&opened.past).await;
    let scores: Vec<_> = past.commits.iter().map(|one| one.scores.all).collect();
    assert_eq!(scores.len(), 4);
    assert_eq!(scores[0], None);
    assert!(scores[2] < scores[1], "{scores:?}");
    assert_eq!(scores[3], scores[1]);
    assert_eq!(scores[3], past.now.all);

    let since = past.commits[2].scores.since(&past.now);
    let better: Vec<_> = since.better.iter().map(|one| &*one.path).collect();
    assert_eq!((better, since.worse), (vec!["src/price.ts"], vec![]));
    assert_eq!(past.commits[1].scores.since(&past.now), Since::default());
    // All of them are from today, so it is the first one with code.
    assert_eq!(past.usual(), Some(&past.commits[1]));
}

#[tokio::test]
async fn a_commit_is_scored_once_unless_the_limits_change() {
    let opened = opened().await;
    let first = score(&opened.past).await;
    git(&opened.one, "commit -q --allow-empty -m more");
    let second = score(&opened.past).await;
    assert_eq!(second.commits.len(), 5);
    let is_same = |(one, other): (&Arc<_>, &Arc<_>)| Arc::ptr_eq(one, other);
    assert!(first.commits.iter().zip(&second.commits).all(is_same));

    let rules = opened.one.join(".rusty/guidelines");
    fs::create_dir_all(&rules).unwrap();
    let strict =
        r#"{ "version": 1, "detectors": { "complex_method": { "threshold": 2 } }, "rules": [] }"#;
    fs::write(rules.join("rules.json"), strict).unwrap();
    let third = score(&opened.past).await;
    assert_ne!(third.made_with, second.made_with);
    assert!(!Arc::ptr_eq(&third.commits[1], &second.commits[1]));
}

#[test]
fn a_new_commit_changes_nothing_about_the_chosen_ones() {
    assert_eq!(choose(vec![1, 2, 3]), [1, 2, 3]);
    assert!(choose(Vec::<u8>::new()).is_empty());
    let chosen = |count: u32| choose((0..count).collect());
    for count in 1..500 {
        let (before, after) = (chosen(count), chosen(count + 1));
        assert!(after.len() <= 40 && (count < 40 || after.len() >= 20));
        let is_new = |one: &&u32| !before.contains(one);
        assert!(after.iter().filter(is_new).count() <= 1, "{count}");
    }
}
