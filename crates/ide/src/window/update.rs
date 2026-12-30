//! Offers a new version, and starts Rusty again with it.

use std::rc::Rc;

use gpui_kit::{
    component::{
        button::{Button, ButtonVariants as _},
        h_flex, v_flex, ActiveTheme as _, Sizable as _,
    },
    *,
};
use rusty_app::updates::Stage;

use crate::rows::quiet;

use super::{leave::Leaving, MainWindow};

impl MainWindow {
    /// The new version, until the user does not want to see it any more.
    pub(super) fn draw_update(&self, cx: &mut Context<Self>) -> Option<Div> {
        let update = self.shared.state.read(cx).update.clone()?;
        let name = format!("update-{}", update.version);
        if self.put_away.contains(&name) {
            return None;
        }
        let later = cx.listener(move |main, _, _, cx| {
            main.put_away.insert(name.clone());
            cx.notify();
        });
        let is_downloading = update.stage == Stage::Downloading;
        let now = Button::new("update-now")
            .primary()
            .xsmall()
            .loading(is_downloading)
            .label(match update.stage {
                Stage::Offered => "Update",
                Stage::Downloading => "Downloading",
                Stage::Ready => "Restart now",
            })
            .on_click(cx.listener(move |main, _, window, cx| match update.stage {
                Stage::Offered => main.shared.app.updates.get(),
                Stage::Downloading => {}
                Stage::Ready => main.restart_to_update(window, cx),
            }));
        let later = Button::new("update-later")
            .ghost()
            .xsmall()
            .label("Later")
            .on_click(later);
        let line = Self::draw_new(&update.version, &update.changes, cx);
        Some(line.child(now).child(later))
    }

    fn draw_new(version: &str, changes: &str, cx: &App) -> Div {
        let color = cx.theme().primary;
        let text = v_flex()
            .flex_1()
            .min_w_0()
            .child(format!("Rusty {version} is here."))
            .child(quiet(changes.to_owned(), cx).text_xs());
        h_flex()
            .w_full()
            .gap_2()
            .px_3()
            .py_1()
            .text_sm()
            .bg(color.opacity(0.1))
            .border_b_1()
            .border_color(color.opacity(0.35))
            .child(text)
    }

    /// The new version was downloaded for the user.
    pub(super) fn follow_update(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.shared.state.read(cx).restart_to_update {
            let state = &self.shared.app.state;
            state.change(|state| state.restart_to_update = false);
            self.restart_to_update(window, cx);
        }
    }

    fn restart_to_update(&self, window: &mut Window, cx: &mut Context<Self>) {
        let restart = Leaving {
            title: "Restart Rusty with the new version?",
            yes: "Restart",
            leave: Rc::new(|main, _, cx| main.install_update(cx)),
        };
        self.leave(restart, window, cx);
    }

    fn install_update(&self, cx: &mut Context<Self>) {
        let updates = self.shared.app.updates.clone();
        cx.spawn(async move |main, cx| {
            let installed = updates.install().await;
            main.update(cx, |main, cx| match installed {
                Ok(()) => cx.restart(),
                Err(why) => main.shared.tell(why, cx),
            })
        })
        .detach_and_log_err(cx);
    }
}
