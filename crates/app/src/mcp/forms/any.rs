//! Servers that have no form of their own.

use super::{address, Form, Kind, Made, Question, Reach};

/// A program on this computer.
pub static PROGRAM: Form = Form {
    name: "program",
    label: "Any program",
    about: "Rusty starts the program in the folder of the project and talks to it directly.",
    usual_name: "",
    token_page: None,
    questions: &[Question {
        name: "command",
        label: "Command",
        hint: "As in a terminal, such as npx -y @example/server. Put words with spaces in quotes.",
        kind: Kind::Needed,
    }],
    adds: Some("variable"),
    make: |answers| {
        let words = shlex::split(answers.get("command"));
        let words = words.ok_or("A quote in the command does not end.")?;
        let mut words = words.into_iter();
        Ok(Made {
            reach: Reach::Program {
                program: words.next().ok_or("The command is empty.")?,
                arguments: words.collect(),
            },
            secrets: Vec::new(),
        })
    },
};

/// An address on the web.
pub static ADDRESS: Form = Form {
    name: "address",
    label: "Any address",
    about: "A server on the web or in your company. If it wants a token, add the header Authorization with the value Bearer and \
            the token.",
    usual_name: "",
    token_page: None,
    questions: &[Question {
        name: "address",
        label: "Address",
        hint: "Such as https://example.com/mcp",
        kind: Kind::Needed,
    }],
    adds: Some("header"),
    make: |answers| {
        Ok(Made {
            reach: Reach::Address(address(answers.get("address"))?),
            secrets: Vec::new(),
        })
    },
};
