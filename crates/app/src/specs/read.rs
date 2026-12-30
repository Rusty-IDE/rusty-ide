//! Reads what there is.

use std::{
    fs,
    path::{Path, PathBuf},
};

use super::{
    head::{self, Status},
    Task,
};

/// The documents of a change, in the order in which they are useful. Any others follow.
const ORDER: [&str; 7] = [
    "spec",
    "design",
    "tasks",
    "verification",
    "research",
    "checklist",
    "change",
];

/// Something with documents.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub kind: Kind,
    pub title: String,
    pub folder: PathBuf,
    pub documents: Vec<Document>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kind {
    /// What the project is, and its principles.
    Project,
    /// Something to build.
    Change(Change),
    /// Something the project can do now.
    Capability,
    /// A change that is over.
    Archived,
}

/// What is special about a change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub status: Status,
    /// The Git branch it is built on, if it has its own.
    pub branch: Option<String>,
    pub tasks: usize,
    pub done: usize,
}

/// A Markdown file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document {
    /// Its name without the ending.
    pub name: String,
    pub file: PathBuf,
}

impl Document {
    /// For the user, such as "Design".
    pub fn label(&self) -> String {
        let mut letters = self.name.chars();
        let first = letters.next().map(|first| first.to_ascii_uppercase());
        first.into_iter().chain(letters).collect()
    }

    /// Its tasks can be ticked.
    pub fn has_tasks(&self) -> bool {
        self.name == "tasks"
    }
}

impl Entry {
    /// Whether it has this document.
    pub fn has(&self, name: &str) -> bool {
        self.documents.iter().any(|one| one.name == name)
    }

    /// What is special when it is a change that is not over.
    pub fn change(&self) -> Option<&Change> {
        match &self.kind {
            Kind::Change(change) => Some(change),
            Kind::Project | Kind::Capability | Kind::Archived => None,
        }
    }

    /// `None` for a folder without documents.
    fn read(folder: PathBuf, kind: impl Fn(&Path) -> Kind) -> Result<Option<Self>, String> {
        let documents = documents(&folder)?;
        let Some(first) = documents.first() else {
            return Ok(None);
        };
        Ok(Some(Self {
            kind: kind(&folder),
            title: title(&folder, first),
            documents,
            folder,
        }))
    }
}

/// The project first, then the changes, the capabilities, and what is over with the newest first.
pub fn entries(specs: &Path) -> Result<Vec<Entry>, String> {
    let of = |place: &str, kind: fn(&Path) -> Kind| {
        let folders = folders(&specs.join(place))?.into_iter();
        let entries = folders.map(|folder| Entry::read(folder, kind));
        let entries: Result<Vec<_>, String> = entries.collect();
        entries.map(|entries| entries.into_iter().flatten().collect::<Vec<_>>())
    };
    let changes = of("changes", |folder| Kind::Change(Change::read(folder)))?;
    let capabilities = of("capabilities", |_| Kind::Capability)?;
    let over = of("archive", |_| Kind::Archived)?.into_iter().rev();
    let project = Entry::read(specs.into(), |_| Kind::Project)?;
    let project = project.map(|project| Entry {
        title: "Project".into(),
        ..project
    });
    let project = project.into_iter().chain(changes);
    Ok(project.chain(capabilities).chain(over).collect())
}

impl Change {
    /// What is missing counts as not done.
    fn read(folder: &Path) -> Self {
        let read = |name| text(&folder.join(name)).unwrap_or_default();
        let (change, tasks) = (read("change.md"), Task::read(&read("tasks.md")));
        Self {
            status: Status::of(&change),
            branch: head::value(&change, "branch"),
            done: tasks.iter().filter(|task| task.is_done).count(),
            tasks: tasks.len(),
        }
    }
}

/// The text of a file.
pub fn text(file: &Path) -> Result<String, String> {
    fs::read_to_string(file).map_err(|why| format!("{}: {why}", file.display()))
}

/// What the change says it is called, or the heading of the first document, or the name of the folder.
fn title(folder: &Path, first: &Document) -> String {
    let said = text(&folder.join("change.md")).ok();
    let said = said.and_then(|change| head::value(&change, "title"));
    let heading = || {
        let text = text(&first.file).ok()?;
        let mut lines = head::without(&text).lines();
        lines.find_map(|line| Some(line.strip_prefix("# ")?.trim().to_owned()))
    };
    let name = || folder.file_name().unwrap_or_default().to_string_lossy();
    said.or_else(heading).unwrap_or_else(|| name().into_owned())
}

fn documents(folder: &Path) -> Result<Vec<Document>, String> {
    let files = inside(folder)?.into_iter();
    let files = files.filter(|path| path.extension().is_some_and(|end| end == "md"));
    let documents = files.filter_map(|file| {
        let name = file.file_stem()?.to_str()?.to_owned();
        // It explains the folder to those who find it without Rusty.
        (name != "README").then_some(Document { name, file })
    });
    let mut documents: Vec<_> = documents.collect();
    let place = |one: &Document| {
        let known = ORDER.iter().position(|name| *name == one.name);
        known.unwrap_or(ORDER.len())
    };
    documents.sort_by_key(place);
    Ok(documents)
}

fn folders(folder: &Path) -> Result<Vec<PathBuf>, String> {
    let all = inside(folder)?.into_iter();
    Ok(all.filter(|path| path.is_dir()).collect())
}

/// By name. Nothing when the folder does not exist.
fn inside(folder: &Path) -> Result<Vec<PathBuf>, String> {
    if !folder.exists() {
        return Ok(Vec::new());
    }
    let read = fs::read_dir(folder).and_then(|all| {
        let paths = all.map(|one| one.map(|one| one.path()));
        paths.collect::<Result<Vec<_>, _>>()
    });
    let mut paths = read.map_err(|why| format!("{}: {why}", folder.display()))?;
    paths.sort();
    Ok(paths)
}
