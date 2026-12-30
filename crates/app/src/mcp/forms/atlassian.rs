//! The servers for Jira and Confluence.
//!
//! Atlassian has one of its own for its cloud. The other one is the open project
//! [mcp-atlassian](https://github.com/sooperset/mcp-atlassian). It has the tools of a product only when it knows its address.

use base64::{engine::general_purpose::STANDARD, Engine as _};

use super::{address, docker, Answers, Form, Kind, Made, Question, Reach};

const TOKENS: &str = "https://id.atlassian.com/manage-profile/security/api-tokens";

const EMAIL: Question = Question {
    name: "email",
    label: "Email of your account",
    hint: "",
    kind: Kind::Needed,
};

const PRODUCTS: &[Question] = &[
    Question {
        name: "jira",
        label: "Address of Jira",
        hint: "Such as https://example.atlassian.net. Empty when you do not want Jira.",
        kind: Kind::Optional,
    },
    Question {
        name: "confluence",
        label: "Address of Confluence",
        hint: "Such as https://example.atlassian.net/wiki. Empty when you do not want Confluence.",
        kind: Kind::Optional,
    },
    EMAIL,
    Question {
        name: "token",
        label: "API token",
        hint: "",
        kind: Kind::Secret,
    },
];

/// Atlassian runs it.
pub static HOSTED: Form = Form {
    name: "atlassian",
    label: "Atlassian",
    about: "Jira and Confluence in the cloud. Runs at Atlassian, so there is nothing to install. An administrator of your \
            company has to allow API tokens for it.",
    usual_name: "atlassian",
    token_page: Some(TOKENS),
    questions: &[
        EMAIL,
        Question {
            name: "token",
            label: "API token",
            hint: "Made with “Create API token with scopes”, and the scopes that end with agent-interface.",
            kind: Kind::Secret,
        },
    ],
    adds: None,
    make: |answers| {
        let both = format!("{}:{}", answers.get("email"), answers.get("token"));
        Ok(Made {
            reach: Reach::Address("https://mcp.atlassian.com/v2/mcp".into()),
            secrets: vec![("Authorization", format!("Basic {}", STANDARD.encode(both)))],
        })
    },
};

/// It is a program of Python.
pub static PROGRAM: Form = Form {
    name: "atlassian-program",
    label: "Atlassian with uv",
    about: "Jira and Confluence. Runs on this computer. The program uvx has to be installed, which is part of uv.",
    usual_name: "atlassian",
    token_page: Some(TOKENS),
    questions: PRODUCTS,
    adds: None,
    make: |answers| {
        Ok(Made {
            reach: Reach::Program {
                program: "uvx".into(),
                arguments: vec!["mcp-atlassian".into()],
            },
            secrets: variables(answers)?,
        })
    },
};

/// Docker runs it on this computer.
pub static DOCKER: Form = Form {
    name: "atlassian-docker",
    label: "Atlassian with Docker",
    about: "Jira and Confluence. Runs on this computer. Docker has to run.",
    usual_name: "atlassian",
    token_page: Some(TOKENS),
    questions: PRODUCTS,
    adds: None,
    make: |answers| {
        let variables = variables(answers)?;
        Ok(Made {
            reach: docker("ghcr.io/sooperset/mcp-atlassian", &variables),
            secrets: variables,
        })
    },
};

fn variables(answers: &Answers) -> Result<Vec<(&'static str, String)>, String> {
    let (email, token) = (answers.get("email"), answers.get("token"));
    let products = [
        ("jira", ["JIRA_URL", "JIRA_USERNAME", "JIRA_API_TOKEN"]),
        (
            "confluence",
            [
                "CONFLUENCE_URL",
                "CONFLUENCE_USERNAME",
                "CONFLUENCE_API_TOKEN",
            ],
        ),
    ];
    let mut variables = Vec::new();
    for (product, names) in products {
        let site = answers.get(product);
        if !site.is_empty() {
            variables.extend(
                names
                    .into_iter()
                    .zip([address(site)?, email.into(), token.into()]),
            );
        }
    }
    if variables.is_empty() {
        return Err("Give the address of Jira, of Confluence or of both.".into());
    }
    Ok(variables)
}
