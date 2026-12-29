//! The rule that makes it possible to bring Rusty to another system.

use std::{fs, io, path::Path};

/// How code asks which system it is on.
const QUESTIONS: [&str; 6] = [
    "target_os",
    "target_family",
    "cfg(unix",
    "cfg(windows",
    "std::os::",
    "env::consts",
];

fn ask_for_the_system(folder: &Path, found: &mut Vec<String>) -> io::Result<()> {
    for entry in fs::read_dir(folder)? {
        let path = entry?.path();
        if path.is_dir() {
            ask_for_the_system(&path, found)?;
        } else if path.extension().is_some_and(|kind| kind == "rs") {
            let code = fs::read_to_string(&path)?;
            let asks = QUESTIONS.iter().filter(|question| code.contains(*question));
            found.extend(asks.map(|question| format!("{}: {question}", path.display())));
        }
    }
    Ok(())
}

#[test]
fn no_other_crate_asks_which_system_it_is_on() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let mut found = Vec::new();
    for name in ["app/src", "ide/src"] {
        ask_for_the_system(&crates.join(name), &mut found).unwrap();
    }
    assert!(
        found.is_empty(),
        "This belongs into crates/platform: {found:#?}"
    );
}
