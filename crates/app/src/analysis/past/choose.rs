//! Chooses the commits that get a score.

/// There are never more. A line with more points shows nothing new.
const MOST: usize = 40;

/// Some of them, evenly spread, the first one always among them.
///
/// It takes every second, fourth or eighth one and so on, counted from the beginning. So a new commit changes nothing about the
/// others, and their scores stay useful.
pub fn choose<T>(all: Vec<T>) -> Vec<T> {
    let mut step = 1;
    while all.len().div_ceil(step) > MOST {
        step *= 2;
    }
    all.into_iter().step_by(step).collect()
}
