use std::{fs, sync::Arc, time::Duration};

use crate::{
    library::{Item, Listed, Origin},
    state::AppState,
    tests::{bench, Bench},
};

impl Bench {
    /// Waits until a list looks like this.
    async fn lists(
        &self,
        which: fn(&AppState) -> &Arc<Listed>,
        is_so: impl Fn(&Listed) -> bool,
    ) -> Arc<Listed> {
        let mut state = self.accounts.offers.state.changes();
        let listed = state.wait_for(|state| is_so(which(state)));
        let listed = tokio::time::timeout(Duration::from_secs(20), listed).await;
        let state = listed.expect("it comes soon").unwrap().clone();
        which(&state).clone()
    }
}

fn item<'a>(listed: &'a Listed, name: &str) -> Option<&'a Item> {
    listed.items.iter().find(|item| item.name == name)
}

#[tokio::test]
async fn a_new_skill_is_listed_and_a_broken_file_says_why() {
    let bench = bench(vec![]).await;
    let listed = bench
        .lists(|state| &state.skills, |skills| !skills.items.is_empty())
        .await;
    assert_eq!(item(&listed, "build").unwrap().origin, Origin::RustyOnly);
    let skills = &bench.project.library().skills;
    let file = skills.create(" Review: my code! ".into()).await.unwrap();
    assert!(file.ends_with(".rusty/skills/review-my-code/SKILL.md"));
    let is_there = |skills: &Listed| item(skills, "review-my-code").is_some();
    let listed = bench.lists(|state| &state.skills, is_there).await;
    let origin = &item(&listed, "review-my-code").unwrap().origin;
    assert_eq!(*origin, Origin::Project(Some(file.clone())));
    assert_eq!(listed.problems, [""; 0]);

    skills.create("review my code".into()).await.unwrap_err();
    skills.create("?!".into()).await.unwrap_err();
    fs::write(file, "no head").unwrap();
    let is_broken = |skills: &Listed| !skills.problems.is_empty();
    let listed = bench.lists(|state| &state.skills, is_broken).await;
    assert!(listed.problems[0].contains("review-my-code"), "{listed:?}");
    assert!(item(&listed, "review-my-code").is_none());
}

#[tokio::test]
async fn what_comes_with_rusty_can_be_changed_for_a_project() {
    let bench = bench(vec![]).await;
    let skills = &bench.project.library().skills;
    for name in ["fix", "ways-of-working"] {
        let file = skills.customize(name.into()).await.unwrap();
        assert!(file.starts_with(bench.project.folder().join(".rusty")));
        let listed = skills.list().await;
        assert_eq!(listed.problems, [""; 0]);
        let origin = &item(&listed, name).unwrap().origin;
        assert_eq!(*origin, Origin::Project(Some(file)));
        // It would take away what the user wrote.
        skills.customize(name.into()).await.unwrap_err();
    }
    skills.customize("nothing".into()).await.unwrap_err();
}

#[tokio::test]
async fn a_new_workflow_can_be_started_as_it_is() {
    let bench = bench(vec![]).await;
    let workflows = &bench.project.library().workflows;
    let file = workflows.create("Release a version".into()).await.unwrap();
    let is_there = |workflows: &Listed| !workflows.items.is_empty();
    let listed = bench.lists(|state| &state.workflows, is_there).await;
    let release = item(&listed, "release-a-version").unwrap();
    assert_eq!(release.title, "Release a version");
    assert_eq!(release.about, "First step");
    assert_eq!(release.origin, Origin::Project(Some(file)));
    assert_eq!(listed.problems, [""; 0]);
}
