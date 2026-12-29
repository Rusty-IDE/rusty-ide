//! Writes down what is different in a file, as Git does.

use std::time::Duration;

use similar::TextDiff;

/// How long the shortest way from one text to the other is looked for. After that it is only a correct one.
const PATIENCE: Duration = Duration::from_secs(1);

/// `None` is a file that is not there. The text of something like a picture is left out.
pub fn patch(path: &str, before: Option<&[u8]>, after: Option<&[u8]>) -> String {
    let (old, new) = (quoted("a/", path), quoted("b/", path));
    let mut patch = format!("diff --git {old} {new}\n");
    patch.push_str(match (before, after) {
        (None, _) => "new file mode 100644\n",
        (_, None) => "deleted file mode 100644\n",
        _ => "",
    });
    let (from, to) = (before.unwrap_or_default(), after.unwrap_or_default());
    if from.contains(&0) || to.contains(&0) {
        return patch + &format!("Binary files {old} and {new} differ\n");
    }
    if from == to {
        return patch;
    }
    let nothing = || "/dev/null".to_owned();
    let old = before.map_or_else(nothing, |_| old);
    let new = after.map_or_else(nothing, |_| new);
    patch + &format!("--- {old}\n+++ {new}\n") + &hunks(from, to)
}

fn hunks(from: &[u8], to: &[u8]) -> String {
    let (from, to) = (String::from_utf8_lossy(from), String::from_utf8_lossy(to));
    // The lines of Git end only here, and not at a single carriage return.
    let lines = |text| str::split_inclusive(text, '\n').collect::<Vec<_>>();
    let (from, to) = (lines(&from), lines(&to));
    let mut compare = TextDiff::configure();
    let compare = compare.timeout(PATIENCE).newline_terminated(true);
    let difference = compare.diff_slices(&from, &to);
    difference.unified_diff().to_string()
}

/// In quotes, so that every name is possible.
fn quoted(side: &str, path: &str) -> String {
    let mut quoted = format!("\"{side}");
    for character in path.chars() {
        match character {
            '"' | '\\' => quoted.extend(['\\', character]),
            '\n' => quoted.push_str("\\n"),
            _ => quoted.push(character),
        }
    }
    quoted + "\""
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_changed_line_is_shown_with_those_around_it() {
        let patch = patch("a \"b\".rs", Some(b"1\n2\r\n3"), Some(b"1\nzwei\r\n3"));
        let expected = "diff --git \"a/a \\\"b\\\".rs\" \"b/a \\\"b\\\".rs\"\n\
            --- \"a/a \\\"b\\\".rs\"\n+++ \"b/a \\\"b\\\".rs\"\n\
            @@ -1,3 +1,3 @@\n 1\n-2\r\n+zwei\r\n 3\n\\ No newline at end of file\n";
        assert_eq!(patch, expected);
    }

    #[test]
    fn new_deleted_and_binary_files_say_so() {
        let new = patch("a", None, Some(b"1\n"));
        assert!(
            new.ends_with("--- /dev/null\n+++ \"b/a\"\n@@ -0,0 +1 @@\n+1\n"),
            "{new}"
        );
        let deleted = patch("a", Some(b"1\n"), None);
        assert!(deleted.contains("deleted file"), "{deleted}");
        assert!(
            deleted.ends_with("+++ /dev/null\n@@ -1 +0,0 @@\n-1\n"),
            "{deleted}"
        );
        let empty = patch("a", None, Some(b""));
        assert!(empty.ends_with("new file mode 100644\n"), "{empty}");
        let picture = patch("a", Some(b"\0"), Some(b"\0\0"));
        assert!(picture.ends_with("differ\n"), "{picture}");
    }
}
