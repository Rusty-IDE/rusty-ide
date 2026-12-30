use std::{path::Path, sync::Arc};

use rusty_code_analysis::metrics::{language_of, measure_file};
use rusty_code_health::{detect_file, score_file, DetectorConfig, FileContext, ScoringConfig};

use super::*;

const BAD: &str = "function bad(a) {\n  if (a) { for (;;) { if (a > 1) { while (a) { if (a > 2) { if (a > 3) { return 1; } } } } } }\n  if (a > 4 && a < 9 || a == 12 && !(a > 3 || a < 1)) { return 4; }\n  return 2;\n}\n";

fn file(path: &str, text: &str) -> AnalysedFile {
    let metrics = language_of(path).map(|language| {
        let metrics = measure_file(&language, path, text.as_bytes());
        Arc::new(metrics.unwrap())
    });
    let findings = metrics.as_ref().map(|metrics| {
        let context = FileContext::new(path, metrics);
        detect_file(&context, &DetectorConfig::default())
    });
    AnalysedFile {
        path: path.into(),
        content: String::new(),
        is_test: path.contains("test"),
        users: 3,
        metrics,
        changes: None,
        score: findings
            .as_ref()
            .map(|all| score_file(all, &ScoringConfig::default())),
        findings: findings.unwrap_or_default(),
        runs_on: None,
    }
}

fn health(files: &[(&str, &str)]) -> Health {
    let mut files: Vec<_> = files.iter().map(|(path, text)| file(path, text)).collect();
    files.sort_by(|one, other| one.path.cmp(&other.path));
    let analysis = Analysis {
        files,
        ..Analysis::default()
    };
    Health::of(Arc::new(analysis))
}

fn shown<'a>(health: &'a Health, filter: &Filter) -> Vec<&'a str> {
    health
        .files(filter)
        .iter()
        .map(|file| &*file.path)
        .collect()
}

fn five() -> Health {
    let good = "export const a = 1;\n";
    health(&[
        ("src/a/good.ts", good),
        ("src/a/b/bad.js", BAD),
        ("src/ab/good.test.ts", good),
        ("main.js", BAD),
        ("src/unknown.xyz", ""),
    ])
}

#[test]
fn the_worst_files_are_first_and_a_filter_takes_some_away() {
    let health = five();
    let all = Filter::default();
    let order = [
        "main.js",
        "src/a/b/bad.js",
        "src/a/good.ts",
        "src/ab/good.test.ts",
        "src/unknown.xyz",
    ];
    assert_eq!(shown(&health, &all), order);
    assert_eq!(
        (health.numbers.file_count, health.numbers.unanalysed_count),
        (4, 1)
    );
    let only = |change: fn(&mut Filter)| {
        let mut filter = Filter::default();
        change(&mut filter);
        shown(&health, &filter)
    };
    assert_eq!(only(|all| all.text = " BAD".into()), ["src/a/b/bad.js"]);
    assert_eq!(only(|all| all.folder = Some("src/a".into())), order[1..3]);
    assert_eq!(only(|all| all.folder = Some(".".into())), ["main.js"]);
    // Not what is in its folders, because they have lines of their own.
    assert_eq!(only(|all| all.folder = Some("src".into())), order[4..]);
    assert_eq!(only(|all| all.kind = Some("nested_complexity")), order[..2]);
    assert_eq!(only(|all| all.band = Some(Band::Excellent)), order[2..4]);
    assert_eq!(only(|all| all.without_tests = true).len(), 4);
}

#[test]
fn kinds_and_folders_say_where_to_begin() {
    let health = five();
    let nested = health
        .kinds
        .iter()
        .find(|kind| kind.id == "nested_complexity");
    let nested = nested.map(|kind| (kind.issues, kind.files));
    assert_eq!(nested, Some((2, 2)));
    let folders: Vec<_> = health.folders.iter().map(|one| &*one.path).collect();
    // One level less would be only two lines.
    assert_eq!(folders.len(), 4);
    assert!(folders.contains(&"src/a") && folders.contains(&"."));
}

#[test]
fn the_agent_is_asked_for_all_issues_or_for_one() {
    let health = five();
    let file = health.files(&Filter::default())[0];
    let issues = file.issues();
    assert!(issues.len() > 1);
    assert!(issues.windows(2).all(|two| two[0].points >= two[1].points));
    let path = Path::new("shop/main.js");
    let all = ask_to_fix(file, path, None);
    let count = |text: &str| text.matches("How to fix it").count();
    assert_eq!(count(&all), issues.len());
    assert!(
        all.starts_with("Improve the code in `shop/main.js`."),
        "{all}"
    );
    let one = ask_to_fix(file, path, Some(issues[1].id()));
    assert_eq!(count(&one), 1);
    assert!(one.contains(issues[1].reason()), "{one}");
}

#[test]
fn a_repository_without_code_has_no_score() {
    let health = health(&[]);
    assert_eq!(health.numbers.average, None);
    assert!(health.kinds.is_empty() && health.folders.is_empty());
}

#[test]
fn the_map_shows_files_by_size_in_their_folders() {
    let line = "export const a = 1;\n";
    let health = health(&[
        ("src/main/a/large.ts", &line.repeat(60)),
        ("src/main/a/small.ts", &line.repeat(20)),
        ("src/main/b.ts", &line.repeat(20)),
        ("src/main/empty.ts", ""),
    ]);
    let files = health.files(&Filter::default());
    let tiles = map(&files, "", 400., 300.);
    let named = |tile: &Tile<'_>| match &tile.what {
        What::Folder { path, name } => format!("{path} as {}", name.as_deref().unwrap_or("-")),
        What::File(file) => file.path.clone(),
    };
    let names: Vec<_> = tiles.iter().map(named).collect();
    let expected = [
        "src/main as src/main",
        "src/main/a as a",
        "src/main/a/large.ts",
        "src/main/a/small.ts",
        "src/main/b.ts",
    ];
    assert_eq!(names, expected);
    let area = |tile: &Tile<'_>| tile.place.width * tile.place.height;
    assert!((area(&tiles[2]) / area(&tiles[3]) - 3.).abs() < 0.001);
    for inside in &tiles[1..] {
        assert!(holds(&tiles[0].place, &inside.place), "{:?}", inside.place);
    }

    let only: Vec<_> = map(&files, "src/main/a", 400., 300.)
        .iter()
        .map(named)
        .collect();
    assert_eq!(only, expected[2..4]);
    assert_eq!(map(&files, "", 0., 0.).len(), 0);
}

fn holds(outer: &Place, inner: &Place) -> bool {
    outer.x <= inner.x
        && outer.y <= inner.y
        && inner.x + inner.width <= outer.x + outer.width + 0.001
        && inner.y + inner.height <= outer.y + outer.height + 0.001
}

#[test]
fn squares_fill_the_space_and_are_not_thin() {
    let things = (1..=50).map(|weight| (weight, f64::from(weight)));
    let room = Place {
        x: 10.,
        y: 20.,
        width: 300.,
        height: 200.,
    };
    let places = super::squares::squares(things.collect(), room);
    assert_eq!(places.len(), 50);
    let area: f64 = places
        .iter()
        .map(|(_, place)| place.width * place.height)
        .sum();
    assert!((area - 60_000.).abs() < 0.01);
    for (weight, place) in &places {
        assert!(holds(&room, place), "{place:?}");
        let ratio = place.width / place.height;
        assert!((0.2..5.).contains(&ratio), "{weight}: {place:?}");
    }
}
