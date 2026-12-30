//! What a use of a tool is about, in a few words.

use rusty_core::protocol::ToolArguments;
use serde_json::{Map, Value};

/// The arguments that say best what a tool works on.
const TELLING: [&str; 9] = [
    "path", "file", "request", "query", "pattern", "url", "task", "question", "skill",
];

/// How many characters of the arguments are shown.
const LONGEST_ABOUT: usize = 120;

/// Its first line, not too long.
pub fn about(arguments: &ToolArguments) -> String {
    let all = match arguments {
        ToolArguments::Broken { text, .. } => text.clone(),
        ToolArguments::Json(arguments) => command(arguments)
            .or_else(|| changed_files(arguments))
            .or_else(|| paths(arguments))
            .or_else(|| plan(arguments))
            .or_else(|| telling(arguments))
            .unwrap_or_else(|| arguments.to_string()),
    };
    let line = all.lines().next().unwrap_or_default();
    let mut short: String = line.chars().take(LONGEST_ABOUT).collect();
    if short.len() < all.len() {
        short.push('…');
    }
    short
}

fn command(arguments: &Value) -> Option<String> {
    let program = arguments.get("program")?.as_str()?;
    let rest = arguments.get("arguments").and_then(Value::as_array);
    let rest = rest.into_iter().flatten().filter_map(Value::as_str);
    let words: Vec<_> = std::iter::once(program).chain(rest).collect();
    Some(words.join(" "))
}

fn paths(arguments: &Value) -> Option<String> {
    let paths = arguments.get("paths")?.as_array()?.iter();
    let paths: Vec<_> = paths.filter_map(Value::as_str).collect();
    Some(paths.join(", "))
}

/// How many of the tasks are done.
fn plan(arguments: &Value) -> Option<String> {
    let tasks = arguments.get("tasks")?.as_array()?;
    let is_done = |task: &&Value| task.get("state").is_some_and(|state| state == "done");
    let done = tasks.iter().filter(is_done).count();
    Some(format!("{done} of {} tasks done", tasks.len()))
}

fn changed_files(arguments: &Value) -> Option<String> {
    let changes = arguments.get("changes")?.as_array()?.iter();
    let mut files: Vec<_> = changes
        .filter_map(|change| change.get("path")?.as_str())
        .collect();
    files.dedup();
    Some(files.join(", "))
}

fn telling(arguments: &Value) -> Option<String> {
    if arguments.as_object().is_some_and(Map::is_empty) {
        return Some(String::new());
    }
    let found = TELLING
        .iter()
        .find_map(|name| arguments.get(name)?.as_str());
    found.map(Into::into)
}
