use std::fs;

use tempfile::TempDir;

use super::{has_mention, mention, named, Found, Mention, Results, Search, Wanted};
use crate::Threads;

/// A folder with two repositories. The folder around them ignores one, and that one ignores a file.
fn project() -> TempDir {
    let folder = tempfile::tempdir().unwrap();
    let files = [
        (".gitignore", "shop\n"),
        ("notes.md", "The price is high.\n"),
        ("shop/.gitignore", "made.rs\n"),
        ("shop/made.rs", "price\n"),
        (
            "shop/src/price.rs",
            "fn price() {\n    let Price = prices(price);\n}\n",
        ),
        ("shop/target/price.rs", "price\n"),
        ("shop/src/unit_price.rs", "\n"),
    ];
    for (path, text) in files {
        let path = folder.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    for repository in ["", "shop"] {
        fs::create_dir(folder.path().join(repository).join(".git")).unwrap();
    }
    folder
}

async fn find(wanted: Wanted) -> Result<Results, String> {
    let folder = project();
    let search = Search::new(folder.path(), Threads::current()).unwrap();
    search.find(&wanted).await
}

fn text(text: &str) -> Wanted {
    Wanted {
        text: text.into(),
        ..Wanted::default()
    }
}

/// Every find, as `file:line:text`.
fn finds(results: &Results) -> Vec<String> {
    let files = results.files.iter();
    let finds = files.flat_map(|file| {
        file.lines.iter().flat_map(move |line| {
            let finds = line.finds.iter();
            finds.map(move |find| {
                format!("{}:{}:{}", file.path, line.number, &line.text[find.clone()])
            })
        })
    });
    finds.collect()
}

#[tokio::test]
async fn names_and_lines_are_found_in_all_repositories() {
    let found = find(text("price")).await.unwrap();
    let names: Vec<_> = found.names.iter().map(|name| name.path.as_str()).collect();
    assert_eq!(names, ["shop/src/price.rs", "shop/src/unit_price.rs"]);
    let expected = [
        "notes.md:1:price",
        "shop/src/price.rs:1:price",
        "shop/src/price.rs:2:Price",
        "shop/src/price.rs:2:price",
        "shop/src/price.rs:2:price",
    ];
    assert_eq!(finds(&found), expected);
    assert_eq!(found.files[1].lines[1].text, "let Price = prices(price);");
}

#[tokio::test]
async fn case_words_and_patterns_can_be_asked_for() {
    let case = Wanted {
        case: true,
        ..text("Price")
    };
    let word = Wanted {
        word: true,
        ..text("price")
    };
    let pattern = Wanted {
        pattern: true,
        ..text(r"p\w+\(")
    };
    let in_second_line = |results: &Results| {
        let finds = finds(results).into_iter();
        let finds = finds.filter_map(|find| Some(find.split_once(":2:")?.1.to_owned()));
        finds.collect::<Vec<_>>()
    };
    let table = [
        (case, vec!["Price"]),
        (word, vec!["Price", "price"]),
        (pattern, vec!["prices("]),
    ];
    for (wanted, expected) in table {
        let found = find(wanted.clone()).await.unwrap();
        assert_eq!(in_second_line(&found), expected, "{wanted:?}");
    }
    let broken = Wanted {
        pattern: true,
        ..text("(")
    };
    find(broken).await.unwrap_err();
}

#[test]
fn a_long_line_begins_near_the_find() {
    let matcher = text("ü").matcher().unwrap();
    let line = format!("  {}ü end", "é".repeat(100));
    let line = super::Line::new(1, &line, &matcher);
    assert_eq!(line.text, format!("…{}ü end", "é".repeat(15)));
    assert_eq!(&line.text[line.finds[0].clone()], "ü");
}

#[test]
fn the_best_name_comes_first() {
    let found = |path: &str| Found {
        path: path.into(),
        is_folder: !path.contains('.'),
    };
    let all = ["src", "src/chat", "src/chat/mod.rs", "src/old_chat.rs"].map(found);
    let paths = |typed: &str| {
        let named = named(&all, typed, 3).into_iter();
        named.map(|found| found.path).collect::<Vec<_>>()
    };
    assert_eq!(paths("Chat"), ["src/chat", "src/old_chat.rs"]);
    assert_eq!(paths("chat/m"), ["src/chat/mod.rs"]);
    assert_eq!(paths("(").len(), 0);
    assert_eq!(paths("").len(), 3);
}

#[test]
fn an_at_sign_begins_a_mention_only_before_a_name() {
    let typed = |text: &str| mention(text, text.len()).map(|mention| mention.typed);
    assert_eq!(typed("look at @src/ma"), Some("src/ma".into()));
    assert_eq!(typed("@"), Some(String::new()));
    for text in ["me@home.org", "@src/main.rs and", "no"] {
        assert_eq!(typed(text), None, "{text}");
    }
    let place = mention("a @b c", 4).map(|mention| mention.place);
    assert_eq!(place, Some(2..4));
    assert_eq!(Mention::written("a b.txt"), "@\"a b.txt\" ");
    assert!(has_mention("see (@src)") && has_mention("@\"a b.txt\""));
    assert!(!has_mention("me@home.org") && !has_mention("an @ alone"));
}
