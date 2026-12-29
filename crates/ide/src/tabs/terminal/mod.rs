//! A terminal.
//!
//! What it does is in the app, see [`rusty_app::terminals`]. Here it is drawn (`draw.rs`), and gets the keys (`keys.rs`) and the
//! mouse (`mouse.rs`). `find.rs` is the field for searching.
//!
//! GPUI Kit has no terminal. So we draw the letters ourselves, each in its cell.

mod draw;
mod find;
mod keys;
mod mouse;
mod tab;
mod view;

use std::path::PathBuf;

use gpui_kit::*;
use rusty_app::terminals::{Link, News, Size, Terminal};

use crate::shared::Shared;

#[cfg(test)]
pub use self::draw::letter_size;
pub use self::keys::bind_keys;
use self::{draw::Grid, find::Find};

/// See the module.
pub struct TerminalTab {
    /// Where the shell starts.
    folder: PathBuf,
    shared: Shared,
    /// It starts when it is drawn the first time, because only then its size is known.
    terminal: Option<Terminal>,
    /// Why there is none.
    problem: Option<String>,
    news: News,
    /// The user typed something in it.
    is_used: bool,
    /// Follows the terminal.
    follows: Task<()>,
    /// Where the letters were drawn last.
    grid: Option<Grid>,
    focus: FocusHandle,
    /// Text that an input method is still putting together.
    unfinished: String,
    /// The part of a line that was scrolled.
    scrolled: Pixels,
    find: Option<Find>,
}

/// The shell ended, so the tab has no use any more.
pub struct Ended;

/// The user wants to see this.
pub struct OpenLink(pub Link);

impl EventEmitter<Ended> for TerminalTab {}
impl EventEmitter<OpenLink> for TerminalTab {}

impl TerminalTab {
    pub fn new(folder: PathBuf, shared: Shared, cx: &mut Context<Self>) -> Self {
        Self {
            folder,
            shared,
            terminal: None,
            problem: None,
            news: News::default(),
            is_used: false,
            follows: Task::ready(()),
            grid: None,
            focus: cx.focus_handle(),
            unfinished: String::new(),
            scrolled: px(0.),
            find: None,
        }
    }

    /// Gives the terminal the size of the tab.
    fn fit(&mut self, grid: Grid, cx: &mut Context<Self>) {
        let before = self.grid.replace(grid).map(|before| before.size);
        if before == Some(grid.size) {
            return;
        }
        match &self.terminal {
            Some(terminal) => terminal.resize(grid.size),
            None if self.problem.is_none() => self.start(grid.size, cx),
            None => {}
        }
    }

    fn start(&mut self, size: Size, cx: &mut Context<Self>) {
        let terminal = match self.shared.app.terminals.open(&self.folder, size) {
            Ok(terminal) => terminal,
            Err(why) => {
                self.problem = Some(why);
                // This is called while the tab is drawn, so it has to be drawn again.
                cx.defer(|cx| cx.refresh_windows());
                return;
            }
        };
        let mut news = terminal.news();
        self.follows = cx.spawn(async move |tab, cx| {
            while news.changed().await.is_ok() {
                let now = news.borrow_and_update().clone();
                if tab.update(cx, |tab, cx| tab.heard(now, cx)).is_err() {
                    return;
                }
            }
        });
        self.terminal = Some(terminal);
    }

    fn heard(&mut self, news: News, cx: &mut Context<Self>) {
        let copied = self.terminal.as_ref().and_then(Terminal::take_copied);
        if let Some(text) = copied {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
        }
        // One that nobody used has a problem, and the user should see what it said. The exit code alone does not tell: a shell
        // passes on that of the last command.
        if news.ended == Some(true) || (news.ended.is_some() && self.is_used) {
            cx.emit(Ended);
        }
        self.news = news;
        cx.notify();
    }

    fn copy(&self, cx: &mut Context<Self>) {
        let selected = self.terminal.as_ref().and_then(Terminal::selected);
        if let Some(text) = selected {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
        }
    }

    fn paste_copied(&self, cx: &mut Context<Self>) {
        let copied = cx.read_from_clipboard().and_then(|item| item.text());
        if let Some((terminal, text)) = self.terminal.as_ref().zip(copied) {
            terminal.paste(&text);
        }
    }

    fn clear(&mut self, _: &mut Window, _: &mut Context<Self>) {
        if let Some(terminal) = &self.terminal {
            terminal.clear();
        }
    }
}
