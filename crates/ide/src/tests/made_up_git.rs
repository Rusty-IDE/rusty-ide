//! A Git that only remembers.

use std::{
    path::Path,
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
};

use async_trait::async_trait;
use rusty_app::git::{
    Branch, Change, Commit, Conflict, Git, Head, List, ListedFile, Moment, OldFile, Order, Part,
    Side, Standing, Unfinished,
};

/// Remembers what it should do, and does nothing. In each repository `a.txt` is changed and `b.txt` is new.
#[derive(Default)]
pub struct MadeUpGit {
    pub orders: Mutex<Vec<Order>>,
    /// Then `a.txt` has a conflict, and nothing else is changed.
    pub merges: AtomicBool,
    pub push_succeeds: AtomicBool,
    pub push_problem: Mutex<Option<String>>,
    pub upstream: Mutex<Option<(String, usize)>>,
}

#[async_trait]
impl Git for MadeUpGit {
    async fn look(&self, _: &Path) -> Result<Standing, String> {
        if self.merges.load(Ordering::Relaxed) {
            return Ok(Standing {
                files: vec![conflicting()].into(),
                changed: 1,
                conflicts: 1,
                unfinished: Some(Unfinished::Merge),
                ..Standing::default()
            });
        }
        let upstream = self.upstream.lock().unwrap().clone();
        Ok(Standing {
            upstream: upstream.as_ref().map(|(name, _)| name.clone()),
            ahead_behind_known: upstream.is_some(),
            to_push: upstream.map_or(0, |(_, count)| count),
            head: Head::Branch("main".into()),
            files: vec![changed(), new()].into(),
            changed: 2,
            ..Standing::default()
        })
    }

    async fn lines(&self, _: &Path, file: &ListedFile) -> Result<String, String> {
        Err(format!("{} has no lines.", file.path))
    }

    async fn branches(&self, _: &Path) -> Result<Vec<Branch>, String> {
        Ok(vec![branch("main"), branch("other")])
    }

    async fn commits(
        &self,
        _: &Path,
        branch: Option<&str>,
        most: usize,
    ) -> Result<Vec<Commit>, String> {
        let of = branch.unwrap_or("here");
        // There are more than are read at once.
        let ids = (0..300).map(|number| format!("{of}-{number}"));
        let commits = ids.take(most).map(|id| Commit {
            message: format!("title of {id}"),
            id,
            author: "a".into(),
            age: "now".into(),
            time: "today".into(),
            names: Vec::new(),
            is_only_here: true,
        });
        Ok(commits.collect())
    }

    async fn commit(&self, _: &Path, id: &str) -> Result<String, String> {
        Err(format!("{id} has no lines."))
    }

    async fn committed(&self, _: &Path, _: &str) -> Result<Option<Vec<u8>>, String> {
        Ok(None)
    }

    async fn moments(&self, _: &Path) -> Result<Vec<Moment>, String> {
        let moment = |commit: &str| Moment {
            commit: commit.into(),
            time: 0,
            day: "1 Jan 1970".into(),
        };
        Ok(vec![moment("first"), moment("second")])
    }

    /// `bad.js` was always there, and it was good.
    async fn files_at(&self, _: &Path, _: &str) -> Result<Vec<OldFile>, String> {
        Ok(vec![OldFile {
            path: "bad.js".into(),
            content: "good".into(),
            size: 9,
        }])
    }

    async fn contents(&self, _: &Path, names: &[&str]) -> Result<Vec<Vec<u8>>, String> {
        Ok(names.iter().map(|_| b"good();\n".to_vec()).collect())
    }

    async fn conflict(&self, _: &Path, _: &str) -> Result<Option<Conflict>, String> {
        let side = |name: &str| Side {
            name: name.into(),
            has_file: true,
        };
        let differs = |yours: &str, theirs: &str| Part::Differs {
            yours: yours.into(),
            theirs: theirs.into(),
        };
        Ok(Some(Conflict {
            yours: side("main"),
            theirs: side("other"),
            parts: Some(vec![
                Part::Fits("one\n".into()),
                differs("two\n", "2\n"),
                Part::Fits("three\n".into()),
                differs("four\n", "4\n"),
            ]),
            is_edited: false,
        }))
    }

    async fn run(&self, _: &Path, order: Order) -> Result<(), String> {
        let answer = match &order {
            Order::Push if !self.push_succeeds.load(Ordering::Relaxed) => Err(self
                .push_problem
                .lock()
                .unwrap()
                .clone()
                .unwrap_or_else(|| "The other side is gone.".into())),
            _ => Ok(()),
        };
        self.orders.lock().unwrap().push(order);
        answer
    }
}

pub fn branch(name: &str) -> Branch {
    Branch {
        name: name.into(),
        is_here: true,
        has_more: true,
    }
}

pub fn conflicting() -> ListedFile {
    ListedFile {
        list: List::Conflicts,
        ..changed()
    }
}

pub fn changed() -> ListedFile {
    ListedFile {
        list: List::Changed,
        path: "a.txt".into(),
        before: None,
        change: Change::Edited,
    }
}

pub fn new() -> ListedFile {
    ListedFile {
        list: List::New,
        path: "b.txt".into(),
        before: None,
        change: Change::Added,
    }
}
