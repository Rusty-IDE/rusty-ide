//! Quits, and opens another folder. Restarting for a new version (`update.rs`) goes through here too. All of them close the tabs, so the user is asked first when something would be lost.

use std::{path::PathBuf, rc::Rc, time::Duration};

use gpui_kit::{component::WindowExt as _, FutureExt as _, *};

use crate::{
    tabs::{file::LOST, What},
    Quit,
};

use super::MainWindow;

/// How long a slow disk may hold up the user.
const PATIENCE: Duration = Duration::from_secs(5);

/// What the user wants to do.
pub(super) struct Leaving {
    pub title: &'static str,
    pub yes: &'static str,
    pub leave: Rc<Leave>,
}

pub(super) type Leave = dyn Fn(&mut MainWindow, &mut Window, &mut Context<MainWindow>);

impl MainWindow {
    /// Every way to quit goes through here, except when the system ends the app. Then only what can be done at once is done.
    pub(super) fn ask_before_quitting(window: &Window, cx: &mut Context<Self>) {
        let (main, handle) = (cx.weak_entity(), window.window_handle());
        let closed = main.clone();
        window.on_window_should_close(cx, move |window, cx| {
            // Without the main window nobody could be asked.
            closed.update(cx, |main, cx| main.quit(window, cx)).is_err()
        });
        App::on_action(cx, move |_: &Quit, cx| {
            let main = main.clone();
            // The window is busy with the key that was pressed.
            cx.defer(move |cx| {
                let asked = handle.update(cx, |_, window, cx| {
                    main.update(cx, |main, cx| main.quit(window, cx))
                });
                if !matches!(asked, Ok(Ok(()))) {
                    cx.quit();
                }
            });
        });
        let app = cx.on_app_quit(|main, _| {
            let app = main.shared.app.clone();
            async move {
                app.documents.end().await;
                app.processes.end().await;
            }
        });
        app.detach();
    }

    fn quit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let quit = Leaving {
            title: "Quit Rusty?",
            yes: "Quit",
            leave: Rc::new(|_, _, cx| cx.quit()),
        };
        self.leave(quit, window, cx);
    }

    pub(super) fn open_folder(
        &mut self,
        folder: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let open = Leaving {
            title: "Open another folder?",
            yes: "Open",
            leave: Rc::new(move |main, window, cx| main.open_now(folder.clone(), window, cx)),
        };
        self.leave(open, window, cx);
    }

    fn open_now(&self, folder: PathBuf, window: &Window, cx: &mut Context<Self>) {
        let projects = self.shared.app.projects.clone();
        cx.spawn_in(window, async move |main, cx| {
            let opened = projects.open(folder).await;
            main.update_in(cx, |main, window, cx| match opened {
                // It may be the one that was open already.
                Ok(()) => main.close_all(|what| *what == What::Projects, window, cx),
                Err(why) => main.shared.tell(why, cx),
            })
        })
        .detach_and_log_err(cx);
    }

    /// Saves everything first. Then it asks, or leaves at once.
    pub(super) fn leave(&self, leaving: Leaving, window: &mut Window, cx: &mut Context<Self>) {
        let documents = self.shared.app.documents.clone();
        let clock = cx.background_executor().clone();
        cx.spawn_in(window, async move |main, cx| {
            let saved = documents.settle_all().with_timeout(PATIENCE, &clock).await;
            main.update_in(cx, |main, window, cx| {
                let mut lost = main.sides.read(cx).loses(cx);
                lost.extend(main.bottom.tabs().read(cx).loses(cx));
                if !matches!(saved, Ok(Ok(()))) {
                    lost.insert(LOST);
                }
                if lost.is_empty() {
                    (leaving.leave)(main, window, cx);
                } else {
                    let lost = lost.into_iter().collect::<Vec<_>>().join(" ");
                    ask(leaving, lost.into(), window, cx);
                }
            })
        })
        .detach_and_log_err(cx);
    }
}

fn ask(leaving: Leaving, lost: SharedString, window: &mut Window, cx: &mut Context<MainWindow>) {
    let (main, leaving) = (cx.entity(), Rc::new(leaving));
    // The same question may be there already.
    window.close_all_dialogs(cx);
    window.open_alert_dialog(cx, move |dialog, _, _| {
        let (main, leaving) = (main.clone(), leaving.clone());
        dialog
            .confirm()
            .title(leaving.title)
            .description(lost.clone())
            .ok_text(leaving.yes)
            .on_ok(move |_, window, cx| {
                main.update(cx, |main, cx| (leaving.leave)(main, window, cx));
                true
            })
    });
}
