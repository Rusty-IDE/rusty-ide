//! The window of Rusty IDE.
//!
//! # Where things are
//! - [`window`]: the frame around everything. It opens the tabs and the panels.
//! - [`tabs`]: what a tab is, the place for them, and a folder for each kind.
//! - [`sidebar`]: the same for the panels beside the tabs.
//! - [`mountable`]: what tabs and panels have in common.
//! - [`mod@name`]: the question for a name.
//! - [`theme`]: the colours. [`rows`]: the lines of a list. [`shared`]: what several of these need.
//!
//! What Rusty can do is in the crate `rusty-app`. This one only shows it and passes on what the user does.
//! `ARCHITECTURE.md` says why.

mod auto_mode;
mod lines;
mod mountable;
mod name;
mod orders;
mod rows;
mod shared;
mod sidebar;
mod tabs;
#[cfg(test)]
mod tests;
mod theme;
mod window;

use std::{env, path::PathBuf, process::ExitCode};

use gpui_kit::{assets::Assets, component::TitleBar, *};
use rusty_app::{RustyApp, Threads};
use rusty_platform::this_computer;

use crate::window::MainWindow;

actions!(
    rusty,
    [Quit, CloseTab, MoveTab, OtherSide, Save, ToggleTerminals]
);

/// The first argument of the program can be a folder, which is then opened.
fn main() -> ExitCode {
    let folder = env::args_os().nth(1).map(PathBuf::from);
    let app = Threads::new().and_then(|threads| RustyApp::start(this_computer(), &threads, folder));
    let app = match app {
        Ok(app) => app,
        Err(why) => {
            eprintln!("Rusty IDE cannot start. {why}");
            return ExitCode::FAILURE;
        }
    };
    gpui_kit::application()
        .with_assets(Assets)
        .run(move |cx| open_window(app, cx));
    ExitCode::SUCCESS
}

fn open_window(app: RustyApp, cx: &mut App) {
    gpui_kit::init(cx);
    if let Err(why) = theme::load(cx) {
        eprintln!("The colours of Rusty are missing: {why}");
    }
    bind_keys(cx);
    cx.set_menus(vec![
        Menu::new("Rusty IDE").items([MenuItem::action("Quit Rusty IDE", Quit)]),
        Menu::new("File").items([
            MenuItem::action("Save now", Save),
            MenuItem::action("Close tab", CloseTab),
        ]),
        Menu::new("View").items([
            MenuItem::action("Move tab to the other side", MoveTab),
            MenuItem::action("Go to the other side", OtherSide),
            MenuItem::action("Terminals", ToggleTerminals),
        ]),
    ]);
    // The one window is the app.
    cx.on_window_closed(|cx, _| cx.quit()).detach();
    let options = WindowOptions {
        window_min_size: Some(size(px(720.), px(480.))),
        window_bounds: window::place::last(&app.memory.now(), cx),
        ..TitleBar::window_options()
    };
    gpui_kit::open_window(options, cx, move |window, cx| {
        cx.new(|cx| MainWindow::new(app, window, cx))
    })
    .detach_and_log_err(cx);
    cx.activate(true);
}

/// The keys that work everywhere in the window.
fn bind_keys(cx: &mut App) {
    // The main key of the system: `cmd` on a Mac, and `ctrl` elsewhere.
    let quit = KeyBinding::load("secondary-q", Box::new(Quit), None, false, None, cx);
    let close = KeyBinding::load("secondary-w", Box::new(CloseTab), None, false, None, cx);
    let save = KeyBinding::load("secondary-s", Box::new(Save), None, false, None, cx);
    let to_side = KeyBinding::load("secondary-\\", Box::new(MoveTab), None, false, None, cx);
    let other = KeyBinding::load(
        "secondary-alt-\\",
        Box::new(OtherSide),
        None,
        false,
        None,
        cx,
    );
    cx.bind_keys([quit, close, save, to_side, other].into_iter().flatten());
    // The key above `tab`, on every system, as in other editors.
    cx.bind_keys([KeyBinding::new("ctrl-`", ToggleTerminals, None)]);
    tabs::terminal::bind_keys(cx);
}
