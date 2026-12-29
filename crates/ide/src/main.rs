//! The window of Rusty IDE.
//!
//! # Where things are
//! - [`window`]: the frame around everything: the title bar, the pages to pick, and what went wrong.
//! - [`project`]: the page of an open project, with the list of its chats.
//! - [`chat`]: one conversation.
//! - [`settings`]: the settings page, and picking a model.
//! - [`theme`]: the colours. [`shared`]: what several of these need.
//!
//! What Rusty can do is in the crate `rusty-app`. This one only shows it and passes on what the user does.
//! `ARCHITECTURE.md` says why.

mod chat;
mod project;
mod settings;
mod shared;
#[cfg(test)]
mod tests;
mod theme;
mod window;

use std::{env, path::PathBuf, process::ExitCode};

use gpui_kit::{assets::Assets, component::TitleBar, *};
use rusty_app::{RustyApp, Threads};
use rusty_platform::this_computer;

use crate::window::MainWindow;

actions!(rusty, [Quit]);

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
    cx.on_action(|_: &Quit, cx| cx.quit());
    // The main key of the system: `cmd` on a Mac, and `ctrl` elsewhere.
    let quit = KeyBinding::load("secondary-q", Box::new(Quit), None, false, None, cx);
    cx.bind_keys(quit);
    cx.set_menus(vec![
        Menu::new("Rusty IDE").items([MenuItem::action("Quit Rusty IDE", Quit)])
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
