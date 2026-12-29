//! Everything that is shown in a tab.
//!
//! - `tab.rs` says what a tab is, and `space/` is the place where they are open.
//! - Each kind of tab has a folder: [`changes`], [`chat`], [`mod@file`], [`projects`], [`settings`] and [`terminal`]. In it, `mod.rs` has the state and the
//!   logic, `tab.rs` what it is as a
//!   [`Tab`], and `view.rs` draws it. A bigger one has more files for its parts.
//!
//! A new kind is a folder here, a value of [`What`], and a line in `window/open.rs`. The kinds do not know each other, except
//! that a chat opens the model picker of the settings, and has the
//! buttons of the changes.

pub mod changes;
pub mod chat;
pub mod file;
pub mod projects;
pub mod settings;
mod space;
mod tab;
pub mod terminal;

pub use self::{
    space::{Duplicate, Tabs},
    tab::{AnyTab, Features, State, Tab, What},
};
