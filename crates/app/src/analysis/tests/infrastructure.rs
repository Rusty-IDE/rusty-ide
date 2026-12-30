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
    let (folder, path) = empty();
    let one = path.join("one");
    shop(&one);
    for (path, text) in FILES {
        let path = one.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    git(&one, "add infra Dockerfile .github");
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
