//! What the agent knows how to do.

use std::{
    fs,
    path::{Path, PathBuf},
};

use async_trait::async_trait;
use rusty_core::{
    front_door::Core,
    protocol::{self, Skill, SkillName},
    skills::{USUAL_WAYS, WAYS_FILE},
};

use crate::{threads::blocking, Threads};

use super::{file_name, write_new, Item, Listed, Origin, Shelf};

const FOLDER: &str = ".rusty/skills";

/// The file with the order of the skills is on this shelf, too, because it belongs to them.
const WAYS: &str = "ways-of-working";

/// See the module.
pub struct Skills {
    pub core: Core,
    pub project: PathBuf,
    pub threads: Threads,
}

#[async_trait]
impl Shelf for Skills {
    async fn list(&self) -> Listed {
        let found = self.core.skills().await;
        let project = self.project.clone();
        let skills = found.skills;
        let items = blocking(move || Ok(items(&project, skills)));
        Listed {
            items: items.await.unwrap_or_default(),
            problems: found.problems.into_iter().map(|why| why.0).collect(),
        }
    }

    async fn create(&self, title: String) -> Result<PathBuf, String> {
        let name = file_name(&title)?;
        let about = "When the agent should use it. It reads only this line until then.";
        self.write(name, about, "What the agent should do, step by step.")
            .await
    }

    async fn customize(&self, name: String) -> Result<PathBuf, String> {
        if name == WAYS {
            let file = self.project.join(WAYS_FILE);
            return self.write_file(file, USUAL_WAYS.into()).await;
        }
        let core = self.core.clone();
        let found = async move { Ok(core.skills().await) };
        let skills = self.threads.run(found).await?.skills;
        let skill = skills.into_iter().find(|skill| skill.name.0 == name);
        let skill = skill.ok_or("This skill is not there any more.")?;
        self.write(name, &skill.description, &skill.text).await
    }
}

impl Skills {
    async fn write(&self, name: String, about: &str, text: &str) -> Result<PathBuf, String> {
        let file = self.project.join(FOLDER).join(&name).join("SKILL.md");
        let text = format!("---\nname: {name}\ndescription: {about}\n---\n{text}\n");
        self.write_file(file, text).await
    }

    async fn write_file(&self, file: PathBuf, text: String) -> Result<PathBuf, String> {
        let write = move || write_new(&file, &text).map(|()| file);
        self.threads.run(blocking(write)).await
    }
}

fn items(project: &Path, skills: Vec<Skill>) -> Vec<Item> {
    let files = files(project);
    let ways = project.join(WAYS_FILE);
    let ways = Item {
        name: WAYS.into(),
        title: "Ways of working".into(),
        about: "In which order the skills follow each other, for each kind of request.".into(),
        origin: if ways.exists() {
            Origin::Project(Some(ways))
        } else {
            Origin::Rusty
        },
        can_pick: false,
    };
    let skills = skills.into_iter().map(|skill| Item {
        origin: match skill.origin {
            protocol::Origin::Project => {
                let mut files = files.iter();
                let file = files.find(|(name, _)| *name == skill.name.0);
                Origin::Project(file.map(|(_, file)| file.clone()))
            }
            protocol::Origin::BuiltIn if skill.name == SkillName::usual() => Origin::RustyOnly,
            _ => Origin::Rusty,
        },
        title: skill.name.0.clone(),
        name: skill.name.0,
        about: skill.description,
        can_pick: true,
    });
    std::iter::once(ways).chain(skills).collect()
}

/// The skills in the project by name, because the core does not tell where it found them.
fn files(project: &Path) -> Vec<(String, PathBuf)> {
    let folders = fs::read_dir(project.join(FOLDER)).into_iter().flatten();
    let files = folders.flatten().map(|entry| entry.path().join("SKILL.md"));
    let named = files.filter_map(|file| {
        let text = fs::read_to_string(&file).ok()?;
        let name = text.lines().find_map(|line| line.strip_prefix("name:"))?;
        Some((name.trim().trim_matches(['"', '\'']).to_owned(), file))
    });
    named.collect()
}
