//! Reads how all files were at a commit, without changing those on the disk.

use std::path::Path;

use super::{program::For, GitProgram};

/// A commit of the past.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Moment {
    pub commit: String,
    /// In seconds since 1970.
    pub time: i64,
    /// The day here, such as `3 Dec 2026`.
    pub day: String,
}

/// A file at a commit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OldFile {
    pub path: String,
    /// Git knows the content by this name. The same content always has the same one.
    pub content: String,
    /// In bytes.
    pub size: u64,
}

impl GitProgram {
    /// What was merged counts as one step, because that is how the code of this branch changed.
    pub(super) async fn list_moments(&self, repository: &Path) -> Result<Vec<Moment>, String> {
        let log = [
            "log",
            "--first-parent",
            "--reverse",
            "--no-show-signature",
            "--date=format-local:%e %b %Y",
            "--format=%H %ct %cd",
            "HEAD",
            "--",
        ];
        let all = self.ask(repository, &log).await?;
        let moments = all.lines().filter_map(|line| {
            let mut parts = line.splitn(3, ' ');
            Some(Moment {
                commit: parts.next()?.into(),
                time: parts.next()?.parse().ok()?,
                day: parts.next()?.trim().into(),
            })
        });
        Ok(moments.collect())
    }

    pub(super) async fn list_files_at(
        &self,
        repository: &Path,
        commit: &str,
    ) -> Result<Vec<OldFile>, String> {
        let list = ["ls-tree", "-r", "-z", "--long", "--full-tree", commit];
        let all = self.ask(repository, &list).await?;
        let files = all.split('\0').filter_map(|line| {
            let (about, path) = line.split_once('\t')?;
            let mut about = about.split_whitespace();
            // A link is no code, and neither is another repository.
            let is_file = about.next()?.starts_with("100") && about.next()? == "blob";
            is_file.then_some(())?;
            Some(OldFile {
                path: path.into(),
                content: about.next()?.into(),
                size: about.next()?.parse().ok()?,
            })
        });
        Ok(files.collect())
    }

    pub(super) async fn read_contents(
        &self,
        repository: &Path,
        names: &[&str],
    ) -> Result<Vec<Vec<u8>>, String> {
        let read = ["cat-file", "--batch"];
        let input = names.join("\n");
        let run = self
            .program
            .run(For::Looking, repository, &read, input.as_bytes());
        let answer = run.await?.text;
        let mut rest = &answer[..];
        let contents = names.iter().map(|_| next_content(&mut rest));
        let contents: Option<_> = contents.collect();
        contents.ok_or_else(|| "Git does not have all files of the past.".into())
    }
}

/// Each one begins with a line that ends with its size, and there is an end of line after it.
fn next_content(rest: &mut &[u8]) -> Option<Vec<u8>> {
    let end = rest.iter().position(|byte| *byte == b'\n')?;
    let (about, content) = rest.split_at(end + 1);
    let size = str::from_utf8(about).ok()?.trim_end().rsplit(' ').next()?;
    let size: usize = size.parse().ok()?;
    let text = content.get(..size)?;
    *rest = content.get(size + 1..)?;
    Some(text.into())
}
