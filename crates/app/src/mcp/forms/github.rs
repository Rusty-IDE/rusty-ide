//! The server of GitHub: issues, pull requests and code there.

use super::{address, docker, Form, Kind, Made, Question, Reach};

const TOKENS: &str = "https://github.com/settings/tokens";

const TOKEN: Question = Question {
    name: "token",
    label: "Personal access token",
    hint: "With the scopes repo and read:org, or fewer when the agent should do less.",
    kind: Kind::Secret,
};

/// GitHub runs it.
pub static HOSTED: Form = Form {
    name: "github",
    label: "GitHub",
    about: "Runs at GitHub, so there is nothing to install. Only for github.com.",
    usual_name: "github",
    token_page: Some(TOKENS),
    questions: &[TOKEN],
    adds: None,
    make: |answers| {
        let token = format!("Bearer {}", answers.get("token"));
        Ok(Made {
            reach: Reach::Address("https://api.githubcopilot.com/mcp/".into()),
            secrets: vec![("Authorization", token)],
        })
    },
};

/// Docker runs it on this computer.
pub static DOCKER: Form = Form {
    name: "github-docker",
    label: "GitHub with Docker",
    about: "Runs on this computer, and also works with the GitHub of a company. Docker has to run.",
    usual_name: "github",
    token_page: Some(TOKENS),
    questions: &[
        TOKEN,
        Question {
            name: "host",
            label: "GitHub of your company",
            hint: "Its address, such as https://github.example.com. Empty for github.com.",
            kind: Kind::Optional,
        },
    ],
    adds: None,
    make: |answers| {
        let mut variables = vec![(
            "GITHUB_PERSONAL_ACCESS_TOKEN",
            answers.get("token").to_owned(),
        )];
        let host = answers.get("host");
        if !host.is_empty() {
            variables.push(("GITHUB_HOST", address(host)?));
        }
        Ok(Made {
            reach: docker("ghcr.io/github/github-mcp-server", &variables),
            secrets: variables,
        })
    },
};
