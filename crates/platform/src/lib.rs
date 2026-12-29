//! What differs between the systems Rusty runs on.
//!
//! Everything here is behind [`Platform`], the interface that the crate `rusty-app` defines. Each system has a folder. What
//! several of them share, because they are all Unix, is in `unix`.
//!
//! For a new system, write a folder beside `macos` with a `ThisComputer`, and name it below. `ARCHITECTURE.md` says
//! what is known about each one.

#[cfg(target_os = "macos")]
mod macos;
#[cfg(unix)]
mod unix;

use std::sync::Arc;

use rusty_app::platform::Platform;

#[cfg(target_os = "macos")]
use macos as system;

#[cfg(not(target_os = "macos"))]
compile_error!(
    "Rusty IDE does not know this system yet. crates/platform/src/lib.rs says what to do."
);

/// The system this app runs on.
pub fn this_computer() -> Arc<dyn Platform> {
    Arc::new(system::ThisComputer::default())
}
