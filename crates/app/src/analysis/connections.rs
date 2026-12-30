//! Who uses a file, and which tests belong to it. Nothing is run for that: imports and names tell it.

use std::collections::{BTreeSet, HashMap, HashSet};

use rusty_code_health::TestLinks;
use rusty_repo_model::{
    repository_intelligence::{RepositorySnapshot, RootRelativePath},
    test_files::is_test_file,
};

use super::measure::Measured;

/// See the module.
pub struct Connections<'a> {
    /// The files that import each file.
    users: HashMap<&'a RootRelativePath, BTreeSet<&'a RootRelativePath>>,
    /// What the tests are about, going by their names.
    tested: HashSet<String>,
    tests: u32,
}

impl<'a> Connections<'a> {
    pub fn new(snapshot: &'a RepositorySnapshot, files: &[Measured]) -> Self {
        let mut users = HashMap::<_, BTreeSet<_>>::new();
        for edge in &snapshot.imports.edges {
            let user = &edge.fact.importing_file;
            if let Some(used) = edge.resolution.target_file().filter(|used| *used != user) {
                users.entry(used).or_default().insert(user);
            }
        }
        let tests = || files.iter().filter(|file| file.is_test);
        Self {
            users,
            tested: tests().map(|file| topic(&file.path)).collect(),
            tests: count(tests()),
        }
    }

    /// How many files import this one.
    pub fn users(&self, file: &Measured) -> u32 {
        count(self.users_of(&file.place))
    }

    /// How many files import a file that is used more than most: four of five files have no more.
    pub fn many_users(&self, files: &[Measured]) -> Option<u32> {
        let mut all: Vec<_> = files.iter().map(|file| self.users(file)).collect();
        all.sort_unstable();
        let place = (all.len() * 4).div_ceil(5).checked_sub(1)?;
        all.get(place).copied()
    }

    pub fn tests_of(&self, file: &Measured) -> TestLinks {
        let is_test = |user: &&RootRelativePath| is_test_file(user.as_path());
        let (tests, others): (Vec<_>, Vec<_>) = self.users_of(&file.place).partition(is_test);
        let is_tested = |user: &&RootRelativePath| self.users_of(user).any(|one| is_test(&one));
        let topic = topic(&file.path);
        let functions = file.metrics.iter().flat_map(|metrics| &metrics.functions);
        TestLinks {
            test_files: count(tests),
            indirect: count(others.into_iter().filter(is_tested)),
            sibling: !topic.is_empty() && self.tested.contains(&topic),
            in_file: functions.into_iter().any(|function| function.test),
            repo_tests: self.tests,
        }
    }

    fn users_of(&self, file: &RootRelativePath) -> impl Iterator<Item = &'a RootRelativePath> + '_ {
        self.users.get(file).into_iter().flatten().copied()
    }
}

fn count<T>(all: impl IntoIterator<Item = T>) -> u32 {
    all.into_iter()
        .fold(0, |count: u32, _| count.saturating_add(1))
}

/// What a file is about: `FooTest.java`, `foo_test.go`, `foo.spec.ts` and `test_foo.py` are all about `foo`.
pub fn topic(path: &str) -> String {
    let name = path.rsplit('/').next().unwrap_or(path).to_lowercase();
    let mut name = name.rsplit_once('.').map_or(&*name, |(name, _)| name);
    let ends = [
        ".test", ".spec", "_test", "_spec", "-test", "-spec", "tests", "test",
    ];
    name = ends
        .iter()
        .find_map(|end| name.strip_suffix(end))
        .unwrap_or(name);
    let mut begins = ["test_", "test-"].iter();
    name = begins
        .find_map(|begin| name.strip_prefix(begin))
        .unwrap_or(name);
    name.trim_matches(['_', '-', '.']).into()
}

#[cfg(test)]
mod tests {
    use super::topic;

    #[test]
    fn a_test_is_about_the_same_as_its_file() {
        let tests = [
            "src/FooTest.java",
            "a/foo_test.go",
            "foo.spec.ts",
            "test_foo.py",
        ];
        for path in tests.into_iter().chain(["src/Foo.cs"]) {
            assert_eq!(topic(path), "foo", "{path}");
        }
        assert_eq!(topic("tests/tests.rs"), "");
    }
}
