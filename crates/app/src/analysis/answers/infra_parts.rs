//! One module of Terraform or unit of Terragrunt, with everything in it.

use rusty_infra_analysis::{
    graph::{Declared, Unit},
    TerraformModule,
};

use super::{
    infra_map::{folder_of, users},
    text::{list, Card},
    view::View,
};

/// So many resources, inputs or outputs are named.
const MOST: usize = 60;

pub fn module(view: &View<'_>, place: &str, module: &TerraformModule) -> String {
    let calls = module.calls.iter().map(|call| {
        let version = call.version.as_ref();
        let version = version.map_or(String::new(), |version| format!(" {version}"));
        let place = at(&call.path, call.line);
        format!("{} = {}{version} {place}", call.name, call.source)
    });
    let inputs = module.variables.iter().map(|one| {
        let needed = if module.required.contains(&one.name) {
            " (required)"
        } else {
            ""
        };
        format!("{}{needed} {}", one.name, at(&one.path, one.line))
    });
    let users = users(view, place);
    let used_by = if users.is_empty() {
        "nobody in this repository".into()
    } else {
        users
    };
    Card::new(format!("{}/ (module of Terraform)", view.shown(place)))
        .line("State in", module.state.clone().unwrap_or_default())
        .line("Providers", list(module.providers.iter().cloned(), MOST))
        .line("Used by", used_by)
        .line("Uses modules", list(calls, MOST))
        .line("Resources", declared(&module.resources))
        .line("Only read", declared(&module.data))
        .line("Inputs", list(inputs, MOST))
        .line("Outputs", declared(&module.outputs))
        .finish()
}

pub fn unit(view: &View<'_>, unit: &Unit) -> String {
    let place = folder_of(&unit.path);
    let unknown = unit.dependencies.iter().filter(|one| one.target.is_none());
    let unknown = unknown.map(|one| one.written.clone());
    Card::new(format!("{}/ (unit of Terragrunt)", view.shown(place)))
        .line("Uses", view.list(view.graph.used(&unit.path), MOST))
        .line(
            "Needs, but the path is only known while it runs",
            list(unknown, MOST),
        )
        .line("Needed by", users(view, place))
        .finish()
}

fn declared(all: &[Declared]) -> String {
    let all = all.iter();
    list(
        all.map(|one| format!("{} {}", one.name, at(&one.path, one.line))),
        MOST,
    )
}

/// `main.tf:3`. The folder is in the heading.
fn at(path: &str, line: u32) -> String {
    let name = path.rsplit('/').next().unwrap_or(path);
    format!("{name}:{line}")
}
