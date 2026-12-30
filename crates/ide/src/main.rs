//! The window of Rusty IDE.
//!
//! # Where things are
//! - [`window`]: the frame around everything. It opens the tabs and the panels.
//! - [`tabs`]: what a tab is, the place for them, and a folder for each kind.
//! - [`sidebar`]: the same for the panels beside the tabs.
//! - [`mountable`]: what tabs and panels have in common.
//! - [`model_picker`]: the list of models, for a chat and for the settings.
//! - [`mod@name`]: the question for a name.
//! - [`theme`]: the colours. [`rows`]: the lines of a list. [`shared`]: what several of these need.
//!
//! What Rusty can do is in the crate `rusty-app`. This one only shows it and passes on what the user does.
//! `ARCHITECTURE.md` says why.

mod auto_mode;
mod lines;
mod model_picker;
mod mountable;
mod name;
mod orders;
mod rows;
mod secret_lines;
mod shared;
mod sidebar;
mod tabs;
#[cfg(test)]
mod tests;
mod theme;
mod window;

use std::{env, path::PathBuf, process::ExitCode, rc::Rc};

use gpui_kit::{assets::Assets, component::TitleBar, *};
use rusty_app::{RustyApp, Threads};
use rusty_platform::this_computer;

use crate::window::MainWindow;

actions!(
    rusty,
    [
        Quit,
        CloseTab,
        MoveTab,
        OtherSide,
        Save,
        AskHere,
        Find,
        FindInAll,
        ToggleTerminals
    ]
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
            MenuItem::action("Chat about these lines", AskHere),
            MenuItem::action("Close tab", CloseTab),
        ]),
        Menu::new("View").items([
            MenuItem::action("Search in all files", FindInAll),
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

/// Where the user writes code. It is a name the library gives.
const IN_CODE: &str = "Input && mode == editor";

/// The keys of the window.
fn bind_keys(cx: &mut App) {
    // Nothing but the lines that the user edits.
    let in_code = KeyBindingContextPredicate::parse(IN_CODE).ok().map(Rc::new);
    let keys: [(&str, Box<dyn Action>, _); 8] = [
        ("q", Box::new(Quit), None),
        ("w", Box::new(CloseTab), None),
        ("s", Box::new(Save), None),
        ("\\", Box::new(MoveTab), None),
        ("alt-\\", Box::new(OtherSide), None),
        // In a file the editor has its own search.
        ("f", Box::new(Find), None),
        ("shift-f", Box::new(FindInAll), None),
        ("enter", Box::new(AskHere), in_code),
    ];
    // The main key of the system: `cmd` on a Mac, and `ctrl` elsewhere.
    let bindings = keys.into_iter().filter_map(|(key, action, context)| {
        KeyBinding::load(
            &format!("secondary-{key}"),
            action,
            context,
            false,
            None,
            cx,
        )
        .ok()
    });
    let bindings: Vec<_> = bindings.collect();
    cx.bind_keys(bindings);
    // The key above `tab`, on every system, as in other editors.
    cx.bind_keys([KeyBinding::new("ctrl-`", ToggleTerminals, None)]);
    tabs::terminal::bind_keys(cx);
}
