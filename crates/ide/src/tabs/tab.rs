//! What a tab is.

use std::path::{Path, PathBuf};

use gpui_kit::*;
use rusty_app::chats::ChatId;

use crate::mountable::{AnyMountable, Mountable};

use super::{difference::FileInGit, history::Past, library::Kind, Tabs};

/// What a tab shows. Opening the same thing again goes to the tab it already has.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum What {
    /// The folders to open.
    Projects,
    Settings,
    Integrations,
    /// How good the code is.
    CodeHealth,
    /// What is about to change, and what the project can do.
    Specs,
    /// What the agent did, step by step.
    Runs,
    /// The servers that give the agent more tools.
    McpServers,
    /// The skills or the workflows.
    Library(Kind),
    Chat(ChatId),
    /// What the agent changed in a chat.
    Changes(ChatId),
    File(PathBuf),
    /// What is different in a file of a Git repository.
    Difference(FileInGit),
    /// What does not fit together in a file of a Git repository.
    Conflict(FileInGit),
    /// The commits of a Git repository.
    History(Past),
    /// A shell that starts in this folder. Each one is another terminal.
    Terminal(PathBuf),
}

impl What {
    /// Whether it is gone when another project is opened.
    pub fn is_of_project(&self) -> bool {
        !matches!(self, Self::Projects | Self::Settings)
    }

    /// The same file, after it or a folder around it was moved.
    pub fn moved(&self, from: &Path, to: &Path) -> Option<Self> {
        let Self::File(path) = self else {
            return None;
        };
        let inside = path.strip_prefix(from).ok()?;
        let is_itself = inside.as_os_str().is_empty();
        let new = if is_itself {
            to.into()
        } else {
            to.join(inside)
        };
        Some(Self::File(new))
    }
}

/// Something that can be shown in a tab. This is what a tab adds to a [`Mountable`]. Its actions are in the menu of the tab.
pub trait Tab: Mountable {
    /// What the user can do with the tab.
    fn features(&self, _: &App) -> Features {
        Features::default()
    }

    /// What the user should know while another tab is in front.
    fn state(&self, _: &App) -> State {
        State::Quiet
    }

    /// What is lost when the tab is closed, in a sentence. The user is asked first.
    fn loses(&self, _: &App) -> Option<&'static str> {
        None
    }

    /// The tab came to the front. This also happens after [`Mountable::mount`].
    fn shown(&mut self, _: &mut Window, _: &mut Context<Self>) {}
}

/// See [`Tab::features`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Features {
    pub can_close: bool,
    /// There may be a second tab with the same thing.
    pub can_duplicate: bool,
}

impl Default for Features {
    fn default() -> Self {
        Self {
            can_close: true,
            can_duplicate: false,
        }
    }
}

/// See [`Tab::state`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Quiet,
    Working,
    /// It holds until the user lets it go on.
    Paused,
    /// It waits for the user.
    Asks,
}

/// A [`Tab`] of any kind, as [`Tabs`] sees it. Every `Entity` of one is one.
pub trait AnyTab: AnyMountable {
    fn features(&self, cx: &App) -> Features;
    fn state(&self, cx: &App) -> State;
    fn loses(&self, cx: &App) -> Option<&'static str>;
    fn shown(&self, window: &mut Window, cx: &mut App);
    /// Draws the tabs again when something of it changes.
    fn observe(&self, cx: &mut Context<Tabs>) -> Subscription;
}

impl<T: Tab> AnyTab for Entity<T> {
    fn features(&self, cx: &App) -> Features {
        self.read(cx).features(cx)
    }

    fn state(&self, cx: &App) -> State {
        self.read(cx).state(cx)
    }

    fn loses(&self, cx: &App) -> Option<&'static str> {
        self.read(cx).loses(cx)
    }

    fn shown(&self, window: &mut Window, cx: &mut App) {
        self.update(cx, |tab, cx| tab.shown(window, cx));
    }

    fn observe(&self, cx: &mut Context<Tabs>) -> Subscription {
        cx.observe(self, |_, _, cx| cx.notify())
    }
}
