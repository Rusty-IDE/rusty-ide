//! The ways to set up a server. Every one is a [`Form`]: some questions, and what the answers mean.
//!
//! A new one is a file here and a line in [`FORMS`]. The window draws all of them in the same way.

mod any;
mod atlassian;
mod github;

use std::collections::{BTreeMap, BTreeSet};

use super::{McpServer, Reach};

/// Every form, in the order in which the user sees them.
pub static FORMS: [&Form; 7] = [
    &github::HOSTED,
    &github::DOCKER,
    &atlassian::HOSTED,
    &atlassian::PROGRAM,
    &atlassian::DOCKER,
    &any::PROGRAM,
    &any::ADDRESS,
];

/// See the module.
pub struct Form {
    /// Rusty's name of it, which is saved with a server.
    pub name: &'static str,
    /// Its name for people.
    pub label: &'static str,
    /// What the user needs for it.
    pub about: &'static str,
    /// How such a server is usually called.
    pub usual_name: &'static str,
    /// Where the user gets a token.
    pub token_page: Option<&'static str>,
    pub questions: &'static [Question],
    /// What the user can add besides: `variable`, `header` or nothing.
    pub adds: Option<&'static str>,
    /// What the answers mean. The error is for the user.
    make: fn(&Answers) -> Result<Made, String>,
}

/// Something the user has to tell.
pub struct Question {
    /// Rusty's name of it, which is saved with the answer.
    pub name: &'static str,
    pub label: &'static str,
    pub hint: &'static str,
    pub kind: Kind,
}

/// What a question is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Needed,
    /// May stay empty.
    Optional,
    /// Needed, and never shown again.
    Secret,
}

/// What the user entered.
#[derive(Default, Clone)]
pub struct Draft {
    /// The name of the server.
    pub name: String,
    /// By the names of the questions.
    pub answers: BTreeMap<String, String>,
    /// The names of the variables or headers that the user added.
    pub added: Vec<String>,
    /// The new values for them. Others keep theirs.
    pub values: Vec<(String, String)>,
}

/// A server that can be saved.
#[derive(Clone)]
pub struct Filled {
    pub server: McpServer,
    /// The new values of its variables or headers, by their names.
    pub secrets: Vec<(String, String)>,
}

/// What a form makes of the answers.
struct Made {
    reach: Reach,
    /// The variables of the program or the headers for the address, with their values.
    secrets: Vec<(&'static str, String)>,
}

/// The answers to the questions of a form. One that is needed is never empty.
struct Answers<'a>(&'a BTreeMap<String, String>);

impl Answers<'_> {
    fn get(&self, question: &str) -> &str {
        self.0.get(question).map_or("", |answer| answer.trim())
    }
}

impl Form {
    /// The form that a server was made with.
    pub fn of(server: &McpServer) -> &'static Self {
        let known = FORMS.iter().find(|form| form.name == server.form);
        known.copied().unwrap_or(match server.reach {
            Reach::Program { .. } => &any::PROGRAM,
            Reach::Address(_) => &any::ADDRESS,
        })
    }

    /// Makes a server of what the user entered. The error is for the user.
    pub fn fill(&self, draft: Draft) -> Result<Filled, String> {
        check_name(&draft.name)?;
        let answers = Answers(&draft.answers);
        let is_missing =
            |it: &&Question| it.kind != Kind::Optional && answers.get(it.name).is_empty();
        if let Some(missing) = self.questions.iter().find(is_missing) {
            return Err(format!("“{}” is missing.", missing.label));
        }
        let made = (self.make)(&answers)?;
        let own = made.secrets.iter().map(|(name, _)| (*name).to_owned());
        let names: Vec<_> = own.chain(draft.added).collect();
        check_twice(&names, self.adds.unwrap_or_default())?;
        let own = made.secrets.into_iter();
        let secrets = own.map(|(name, value)| (name.into(), value));
        let mut answers = draft.answers;
        let is_secret = |name: &str| {
            let mut questions = self.questions.iter();
            questions.any(|it| it.name == name && it.kind == Kind::Secret)
        };
        answers.retain(|name, _| !is_secret(name));
        Ok(Filled {
            secrets: secrets.chain(draft.values).collect(),
            server: McpServer {
                name: draft.name,
                is_on: true,
                reach: made.reach,
                secrets: names,
                form: self.name.into(),
                answers,
            },
        })
    }
}

/// The agent sees the name in front of each tool, so it is short and simple.
fn check_name(name: &str) -> Result<(), String> {
    let is_good = |letter: char| {
        letter.is_ascii_lowercase() || letter.is_ascii_digit() || "-_".contains(letter)
    };
    if !name.is_empty() && name.chars().all(is_good) {
        Ok(())
    } else {
        Err("The name has only small letters, digits, hyphens and underscores.".into())
    }
}

fn check_twice(names: &[String], what: &str) -> Result<(), String> {
    let mut seen = BTreeSet::new();
    match names.iter().find(|name| !seen.insert(name.to_lowercase())) {
        Some(name) => Err(format!("The {what} “{name}” is there twice.")),
        None => Ok(()),
    }
}

/// Runs an image with Docker. The variables come from the program itself, so no secret is seen in the list of programs.
fn docker(image: &str, variables: &[(&'static str, String)]) -> Reach {
    let mut arguments = vec!["run", "-i", "--rm"];
    for (name, _) in variables {
        arguments.extend(["-e", *name]);
    }
    arguments.push(image);
    Reach::Program {
        program: "docker".into(),
        arguments: arguments.into_iter().map(Into::into).collect(),
    }
}

/// A web address as people write it, with `https://` in front when there is nothing.
fn address(written: &str) -> Result<String, String> {
    let written = written.trim_end_matches('/');
    let full = if written.contains("://") {
        written.to_owned()
    } else {
        format!("https://{written}")
    };
    match reqwest::Url::parse(&full) {
        Ok(url) if ["http", "https"].contains(&url.scheme()) => Ok(full),
        _ => Err(format!("“{written}” is no web address.")),
    }
}
