//! Measures the files: how long and how complex each function is.

use std::{
    num::NonZero,
    panic::resume_unwind,
    path::Path,
    sync::Arc,
    thread::{self, ScopedJoinHandle},
};

use rusty_code_analysis::metrics::{language_of, measure_file, FileMetrics};
use rusty_repo_model::{
    repository_intelligence::{
        content_hash, read_contained_file, RepositorySnapshot, RootRelativePath,
    },
    test_files::is_test_file,
};
use tokio_util::sync::CancellationToken;

use super::{AnalysedFile, Analysis};

/// Longer files are not written by people.
pub const LONGEST: u64 = 2 * 1024 * 1024;

/// A file and its numbers.
pub struct Measured {
    pub place: RootRelativePath,
    /// The same as text.
    pub path: String,
    /// Is different when the content is.
    pub content: String,
    pub is_test: bool,
    /// `None` when it could not be read.
    pub metrics: Option<Arc<FileMetrics>>,
}

/// Measures all files, by their path. What did not change since the analysis `before` is taken from there.
pub fn measure(
    snapshot: &RepositorySnapshot,
    before: &Analysis,
    stop: &CancellationToken,
) -> Vec<Measured> {
    let root = Path::new(&snapshot.graph.id.0);
    let files = &snapshot.graph.source_files;
    let mut measured = in_parallel(files, stop, |place| measure_one(root, place, before));
    measured.sort_unstable_by(|one, other| one.place.cmp(&other.place));
    measured
}

/// Does something with each of them, in any order, on half of the processors. The other half is for the user.
pub fn in_parallel<T: Sync, D: Send>(
    all: &[T],
    stop: &CancellationToken,
    one: impl Fn(&T) -> D + Sync,
) -> Vec<D> {
    let workers = thread::available_parallelism().map_or(1, NonZero::get);
    let workers = workers.div_ceil(2);
    let one = &one;
    thread::scope(|scope| {
        let work = |worker| {
            let mine = all.iter().skip(worker).step_by(workers);
            let mine = mine.take_while(|_| !stop.is_cancelled());
            mine.map(one).collect()
        };
        let started: Vec<ScopedJoinHandle<'_, Vec<_>>> = (0..workers)
            .map(|worker| scope.spawn(move || work(worker)))
            .collect();
        // Without the results of a thread that broke, the whole would be wrong.
        let done = started
            .into_iter()
            .map(|one| one.join().unwrap_or_else(|why| resume_unwind(why)));
        done.flatten().collect()
    })
}

fn measure_one(root: &Path, place: &RootRelativePath, before: &Analysis) -> Measured {
    let bytes = read_contained_file(root, place.as_path(), LONGEST).unwrap_or_default();
    let known = before.file(&place.as_path().display().to_string());
    let known = known.filter(|file| file.content == content_hash(&bytes));
    let known = known.filter(|file| file.metrics.is_some());
    known
        .and_then(Measured::again)
        .unwrap_or_else(|| Measured::new(place.clone(), &bytes))
}

impl Measured {
    pub fn new(place: RootRelativePath, text: &[u8]) -> Self {
        let path = place.as_path().display().to_string();
        let metrics = language_of(&path).and_then(|language| {
            let metrics = measure_file(&language, &path, text);
            metrics.ok().map(Arc::new)
        });
        Self {
            is_test: is_test_file(place.as_path()),
            place,
            path,
            content: content_hash(text),
            metrics,
        }
    }

    /// What is known already.
    pub fn again(file: &AnalysedFile) -> Option<Self> {
        Some(Self {
            place: RootRelativePath::new(&file.path).ok()?,
            path: file.path.clone(),
            content: file.content.clone(),
            is_test: file.is_test,
            metrics: file.metrics.clone(),
        })
    }
}
