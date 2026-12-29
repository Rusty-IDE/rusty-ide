//! Rusty IDE.
//!
//! # Where things are
//! - [`agent`]: everything about the core, the crate `rusty-core`. It knows nothing about windows.
//! - [`chat`]: one conversation: what is shown, the text field, and what the agent asks.
//! - [`project`]: the window: picking a folder, the list of chats, and the model.
//! - [`settings`]: what the app remembers.
//!
//! The core decides, and the window shows. A rule about what the agent may do never belongs here.

mod agent;
mod chat;
mod project;
mod settings;

use std::{env, path::PathBuf, process::ExitCode};

use gpui_kit::{assets::Assets, component::TitleBar, *};

use crate::{agent::Agents, project::MainWindow, settings::Settings};

actions!(rusty, [Quit]);

fn main() -> ExitCode {
    let agents = match Agents::new() {
        Ok(agents) => agents,
        Err(why) => {
            eprintln!("Rusty IDE cannot start: {why}");
            return ExitCode::FAILURE;
        }
    };
    gpui_kit::application()
        .with_assets(Assets)
        .run(move |cx| start(agents, cx));
    ExitCode::SUCCESS
}

/// Opens the window. The first argument of the program can be a folder, which is then opened.
fn start(agents: Agents, cx: &mut App) {
    gpui_kit::init(cx);
    cx.on_action(|_: &Quit, cx| cx.quit());
    cx.bind_keys([KeyBinding::new("cmd-q", Quit, None)]);
    cx.set_menus(vec![
        Menu::new("Rusty IDE").items([MenuItem::action("Quit Rusty IDE", Quit)])
    ]);
    // The one window is the app.
    cx.on_window_closed(|cx, _| cx.quit()).detach();
    let folder = env::args_os().nth(1).map(PathBuf::from);
    let options = WindowOptions {
        window_min_size: Some(size(px(640.), px(420.))),
        ..TitleBar::window_options()
    };
    gpui_kit::open_window(options, cx, move |window, cx| {
        cx.new(|cx| MainWindow::new(agents, Settings::load(), folder, window, cx))
    })
    .detach_and_log_err(cx);
    cx.activate(true);
}
