//! The MCP servers of a project, with one that is a small shell script.

use std::{collections::BTreeMap, path::PathBuf, sync::Arc, time::Duration};

use serde_json::json;

use crate::{
    mcp::{Answer, Draft, Filled, Form, McpServers, Reach, FORMS},
    saved::Saved as _,
};

use super::{bench, Bench, Turn};

const SCRIPT: &str = r#"
while read -r line; do
  id=${line#*\"id\":}; id=${id%%[,\}]*}
  case "$line" in
    *'"method":"initialize"'*) result='{"protocolVersion":"2025-06-18","capabilities":{"tools":{}},"serverInfo":{"name":"notes","version":"1"}}' ;;
    *'"method":"notifications/'*) continue ;;
    *'"method":"tools/list"'*) result='{"tools":[{"name":"look","description":"Looks.","inputSchema":{"type":"object"},"annotations":{"readOnlyHint":true}}]}' ;;
    *'"name":"look"'*) result='{"content":[{"type":"text","text":"the token is '"$TOKEN"'"}]}' ;;
    *) printf '{"jsonrpc":"2.0","id":%s,"error":{"code":-32601,"message":"no"}}\n' "$id"; continue ;;
  esac
  printf '{"jsonrpc":"2.0","id":%s,"result":%s}\n' "$id" "$result"
done
"#;

fn form(name: &str) -> &'static Form {
    FORMS.iter().find(|form| form.name == name).unwrap()
}

fn draft(name: &str, answers: &[(&str, &str)]) -> Draft {
    let answers = answers.iter();
    let answers = answers.map(|(name, answer)| ((*name).into(), (*answer).into()));
    Draft {
        name: name.into(),
        answers: answers.collect(),
        ..Draft::default()
    }
}

/// The script, which gets a variable.
fn notes(bench: &Bench, token: &str) -> Filled {
    std::fs::write(bench.folder.path().join("notes server.sh"), SCRIPT).unwrap();
    let mut draft = draft("notes", &[("command", "sh 'notes server.sh'")]);
    draft.added = vec!["TOKEN".into()];
    draft.values = vec![("TOKEN".into(), token.into())];
    form("program").fill(draft).unwrap()
}

/// Waits until the server answered.
async fn answer(servers: &Arc<dyn McpServers>, name: &str) -> Answer {
    let mut answers = servers.answers();
    let known = answers.wait_for(|known| {
        let answer = known.get(name);
        answer.is_some_and(|answer| *answer != Answer::Waiting)
    });
    let known = tokio::time::timeout(Duration::from_secs(20), known).await;
    let known = known.unwrap().unwrap().clone();
    known[name].clone()
}

fn keys(bench: &Bench) -> BTreeMap<String, String> {
    let all = bench.drawer.0.lock().unwrap().clone();
    let mcp = all.into_iter().filter(|(name, _)| name.starts_with("mcp:"));
    mcp.collect()
}

#[tokio::test]
async fn the_agent_uses_a_server_until_it_is_turned_off() {
    let turns = vec![
        Turn::Call("mcp__notes__look", json!({})),
        Turn::Say("done"),
        Turn::Say("again"),
    ];
    let mut bench = bench(turns).await;
    let servers = bench.project.mcp().clone();
    servers.put(notes(&bench, "secret-1")).await.unwrap();
    let Answer::Works(tools) = answer(&servers, "notes").await else {
        panic!("it works");
    };
    assert_eq!((&*tools[0].name, tools[0].only_reads), ("look", true));
    // The settings are a file that anyone can read.
    let saved = std::fs::read_to_string(bench.folder.path().join("settings.json")).unwrap();
    assert!(saved.contains("TOKEN") && !saved.contains("secret-1"));

    bench.say("look");
    bench.ends().await;
    let sent = |place: usize| bench.provider.bodies.lock().unwrap()[place].to_string();
    assert!(sent(0).contains("mcp__notes__look"));
    assert!(sent(1).contains("the token is"));

    servers.switch("notes").unwrap();
    assert!(servers.answers().borrow().is_empty());
    bench.say("again");
    bench.ends().await;
    let last = bench.provider.bodies.lock().unwrap()[2]["tools"].to_string();
    assert!(!last.contains("mcp__notes__look"));
}

#[tokio::test]
async fn nothing_is_left_of_what_a_server_has_no_more() {
    let bench = bench(vec![]).await;
    let servers = bench.project.mcp().clone();
    servers.put(notes(&bench, "secret-1")).await.unwrap();
    assert_eq!(keys(&bench).into_values().collect::<Vec<_>>(), ["secret-1"]);
    let absent = draft("notes", &[("command", "no-such-program")]);
    let absent = form("program").fill(absent).unwrap();
    servers.put(absent).await.unwrap();
    assert!(keys(&bench).is_empty());
    let Answer::Fails(why) = answer(&servers, "notes").await else {
        panic!("there is no such program");
    };
    assert!(why.contains("does not start"), "{why}");
    servers.put(notes(&bench, "secret-2")).await.unwrap();
    servers.remove("notes".into()).await.unwrap();
    assert!(keys(&bench).is_empty() && servers.all().is_empty());
}

#[tokio::test]
async fn a_project_takes_over_the_servers_of_another_one() {
    let bench = bench(vec![]).await;
    let other = PathBuf::from("/work/other");
    let server = notes(&bench, "").server;
    let edit = |settings: &mut crate::settings::Settings| {
        settings.mcp_servers.insert(other.clone(), vec![server]);
    };
    bench.settings.change(Box::new(edit)).unwrap();
    let key = "mcp: /work/other: notes: TOKEN".to_owned();
    bench
        .drawer
        .0
        .lock()
        .unwrap()
        .insert(key, "secret-3".into());

    let servers = bench.project.mcp().clone();
    assert!(servers.all().is_empty());
    assert_eq!(servers.others(), std::slice::from_ref(&other));
    servers.copy_from(other).await.unwrap();
    assert_eq!(servers.all().len(), 1);
    assert_eq!(
        keys(&bench).into_values().collect::<Vec<_>>(),
        ["secret-3"; 2]
    );
    assert!(matches!(answer(&servers, "notes").await, Answer::Works(_)));
}

#[test]
fn the_forms_know_what_their_servers_want() {
    let github = form("github-docker").fill(draft(
        "github",
        &[("token", "t"), ("host", "github.example.com/")],
    ));
    let github = github.unwrap();
    assert_eq!(
        github.server.reach.label(),
        "docker run -i --rm -e GITHUB_PERSONAL_ACCESS_TOKEN -e GITHUB_HOST ghcr.io/github/github-mcp-server"
    );
    let host = ("GITHUB_HOST".into(), "https://github.example.com".into());
    assert_eq!(github.secrets[1], host);
    let answers = github.server.answers.keys().collect::<Vec<_>>();
    assert_eq!(answers, ["host"], "the token is not in the settings");

    let account = [("email", "a@b.c"), ("token", "t")];
    let hosted = form("atlassian").fill(draft("jira", &account)).unwrap();
    let basic = ("Authorization".into(), "Basic YUBiLmM6dA==".into());
    assert_eq!(hosted.secrets, [basic]);
    let form = form("atlassian-program");
    assert!(form.fill(draft("jira", &account)).is_err(), "no product");
    let jira = [account[0], account[1], ("jira", "example.atlassian.net")];
    let jira = form.fill(draft("jira", &jira)).unwrap();
    let names = ["JIRA_URL", "JIRA_USERNAME", "JIRA_API_TOKEN"];
    assert_eq!(jira.server.secrets, names);
}

#[test]
fn wrong_answers_are_told() {
    let program = |name: &str, command: &str| {
        let filled = form("program").fill(draft(name, &[("command", command)]));
        filled.map(|filled| filled.server.reach)
    };
    let expected = Reach::Program {
        program: "npx".into(),
        arguments: vec!["-y".into(), "two words".into()],
    };
    assert_eq!(program("a-1", "npx -y 'two words'"), Ok(expected));
    for (name, command) in [
        ("", "npx"),
        ("Two words", "npx"),
        ("a", " "),
        ("a", "npx 'x"),
    ] {
        program(name, command).unwrap_err();
    }
    let address = |url: &str| form("address").fill(draft("a", &[("address", url)]));
    assert!(address("https://example.com/mcp").is_ok());
    assert!(address("file:///etc").is_err());
    let mut twice = draft("a", &[("command", "npx")]);
    twice.added = vec!["TOKEN".into(), "token".into()];
    assert!(form("program").fill(twice).is_err());
}
