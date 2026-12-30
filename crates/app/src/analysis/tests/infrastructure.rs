//! Files such as Terraform and pipelines.

use rusty_core::{analysis::ProjectAnalysis as _, protocol::WorkspacePath};
use rusty_infra_analysis::InfraKind;

use super::{
    answers::{answers, change, has},
    *,
};

const MAIN: &str = "resource \"aws_vpc\" \"main\" {\n  cidr_block = var.range\n}\n";
const OPEN: &str = "resource \"aws_security_group\" \"web\" {\n  ingress {\n    from_port   = 22\n    to_port     = 22\n    cidr_blocks = [\"0.0.0.0/0\"]\n  }\n}\n";

const FILES: [(&str, &str); 9] = [
    ("infra/main.tf", MAIN),
    ("infra/variables.tf", "variable \"range\" {\n  type        = string\n  description = \"All addresses.\"\n}\n\n# Nobody uses it.\nvariable \"old\" {}\n"),
    (".github/workflows/ci.yml", "on: push\njobs:\n  test:\n    runs-on: ubuntu-latest\n    steps:\n      - uses: acme/build@main\n"),
    ("Dockerfile", "FROM ubuntu\n"),
    ("settings.yaml", "color: red\n"),
    // None of these belongs to the project.
    (".gitignore", "made/\n.env\n*.pem\n*.tfstate\n.terraform/\n"),
    ("made/Dockerfile", "FROM ubuntu\n"),
    ("node_modules/a/Dockerfile", "FROM ubuntu\n"),
    (".rusty/run.sh", "echo $a\n"),
];

async fn cloud() -> (TempDir, Bench, Arc<Project>, Arc<Analysis>) {
    cloud_with(&FILES).await
}

async fn cloud_with(files: &[(&str, &str)]) -> (TempDir, Bench, Arc<Project>, Arc<Analysis>) {
    let (folder, path) = empty();
    let one = path.join("one");
    shop(&one);
    for (path, text) in files {
        let path = one.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    git(&one, "add .");
    git(&one, "commit -q -m cloud");
    let (bench, project) = open(&path).await;
    let all = until(&project, |all| all.len() == 1).await;
    let analysis = all[&one].clone();
    (folder, bench, project, analysis)
}

#[tokio::test]
async fn it_is_analysed_beside_the_code() {
    let (_folder, _bench, _project, analysis) = cloud().await;
    let wanted = [
        ".github/workflows/ci.yml",
        "Dockerfile",
        "infra/main.tf",
        "infra/variables.tf",
        "src/price.test.ts",
        "src/price.ts",
        "src/shop.ts",
    ];
    assert_eq!(paths(&analysis), wanted);
    let file = |path| analysis.file(path).unwrap();
    let runs_on = file("infra/variables.tf").runs_on.unwrap();
    assert_eq!((runs_on.kind, runs_on.lines), (InfraKind::Terraform, 5));
    assert_eq!(file("src/shop.ts").runs_on, None);
    // Another file says whether a variable is used.
    let issues = file("infra/variables.tf").issues();
    let unused = issues
        .iter()
        .find(|one| one.name() == "Terraform: unused variable");
    assert_eq!(unused.unwrap().lines().0, 7);
    let docker = file("Dockerfile");
    assert!(docker.health().unwrap() < 10. && docker.changes.is_some());

    let health = Health::of(analysis.clone());
    let only = Filter {
        only_infrastructure: true,
        ..Filter::default()
    };
    assert_eq!(health.files(&only).len(), 4);
    let known = health.kinds.iter().any(|kind| kind.id == "df_latest_tag");
    assert!(health.has_infrastructure() && known);
}

#[tokio::test]
async fn the_agent_gets_answers_about_it() {
    let (_folder, _bench, project, _) = cloud().await;
    let answers = answers(&project);
    let docker = [WorkspacePath::new("one/Dockerfile").unwrap()];
    let text = answers.context(&docker).await.unwrap();
    has(
        &text,
        &["one/Dockerfile (1 line, Docker)", "- Code health: "],
    );
    assert!(!text.contains("imports it"), "{text}");
    let text = answers.health(&docker).await.unwrap();
    has(
        &text,
        &[
            "the same as at the last commit",
            "Docker: latest tag",
            "How to improve:",
        ],
    );
}

#[tokio::test]
async fn a_change_that_opens_a_door_is_always_worse() {
    let (_folder, _bench, project, _) = cloud().await;
    let answers = answers(&project);
    let opens = [change(
        "one/infra/main.tf",
        Some(MAIN),
        &format!("{MAIN}\n{OPEN}"),
    )];
    let text = answers.made_worse(&opens).await.unwrap().unwrap();
    has(&text, &["one/infra/main.tf\n", "Security: open ingress"]);
    // It was open before.
    let still = [change(
        "one/infra/main.tf",
        Some(OPEN),
        &format!("# a\n{OPEN}"),
    )];
    assert_eq!(answers.made_worse(&still).await.unwrap(), None);
}

const LIVE: &str = "terraform {\n  backend \"s3\" {}\n}\nmodule \"net\" {\n  source = \"../../modules/net\"\n  range  = \"10.0.0.0/16\"\n}\n";
const APP: &str = "terraform {\n  source = \"../../modules/net\"\n}\ndependency \"db\" {\n  config_path = \"../db\"\n}\n";

const CONNECTED: [(&str, &str); 7] = [
    ("live/prod/main.tf", LIVE),
    ("modules/net/main.tf", MAIN),
    ("modules/net/inputs.tf", "variable \"range\" {}\n"),
    ("modules/net/open.tf", OPEN),
    ("units/app/terragrunt.hcl", APP),
    ("units/db/terragrunt.hcl", "locals {}\n"),
    ("Dockerfile", "FROM ubuntu:24.04\n"),
];

#[tokio::test]
async fn a_change_of_a_module_reaches_those_who_use_it() {
    let (_folder, _bench, project, _) = cloud_with(&CONNECTED).await;
    let answers = answers(&project);
    let path = |path| [WorkspacePath::new(path).unwrap()];
    let text = answers
        .blast_radius(&path("one/modules/net/inputs.tf"), &["range".into()])
        .await
        .unwrap();
    let reached =
        "- Can break directly: 2 files: one/live/prod/main.tf, one/units/app/terragrunt.hcl";
    has(
        &text,
        &[
            reached,
            "Used by files that depend on them: 1 line in 1 file: one/live/prod/main.tf:6",
        ],
    );
    let text = answers
        .blast_radius(&path("one/units/db"), &[])
        .await
        .unwrap();
    has(&text, &["1 file: one/units/app/terragrunt.hcl"]);
    let text = answers
        .context(&path("one/live/prod/main.tf"))
        .await
        .unwrap();
    has(
        &text,
        &[
            "- Uses: one/modules/net/{inputs.tf, main.tf, open.tf}",
            "- Used by: nothing in this repository",
        ],
    );
}

#[tokio::test]
async fn the_map_shows_how_it_hangs_together() {
    let (_folder, _bench, project, _) = cloud_with(&CONNECTED).await;
    let answers = answers(&project);
    let expected = "one/ (7 files of infrastructure)
- Applied by itself: 
  one/live/prod (0 resources; state in s3; uses ../../modules/net)
- Shared modules: 
  one/modules/net (2 resources; used by one/live/prod, one/units/app)
- Units of Terragrunt, those that others need first: 
  1. one/units/db
  2. one/units/app
- Other files: 
  Docker: one/Dockerfile
- Open security issues: 
  one/modules/net/open.tf:2 ";
    let text = answers.infrastructure(&[]).await.unwrap();
    assert!(text.starts_with(expected), "{text}");

    let paths = ["one/modules/net/main.tf", "one/units/app", "one/src"];
    let paths = paths.map(|path| WorkspacePath::new(path).unwrap());
    let text = answers.infrastructure(&paths).await.unwrap();
    has(
        &text,
        &[
            "one/modules/net/ (module of Terraform)\n- Used by: one/live/prod, one/units/app\n",
            "- Resources: aws_vpc.main main.tf:1, aws_security_group.web open.tf:1",
            "- Inputs: range (required) inputs.tf:1",
            "one/units/app/ (unit of Terragrunt)",
            "one/src/ has no files of infrastructure.",
        ],
    );
}
