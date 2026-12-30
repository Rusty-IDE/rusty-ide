//! What the user hears about while they look at another app.

use gpui_kit::{
    component::{
        button::Button,
        setting::{SettingField, SettingGroup, SettingItem, SettingPage},
        v_flex, IconName, Sizable as _,
    },
    TestSupportExt as _, *,
};
use rusty_app::{notifications::Notifications, settings::NotifyAbout};

use crate::rows::quiet;

use super::{view::page, SettingsPage};

impl SettingsPage {
    pub(super) fn notifications(&self) -> SettingPage {
        let try_out = self.try_out.clone();
        page("Notifications", IconName::Bell).group(
            SettingGroup::new().items([
                self.notify_about("Permissions", "The agent needs one.", |about| {
                    &mut about.permissions
                }),
                self.notify_about("Questions", "The agent has one.", |about| {
                    &mut about.questions
                }),
                self.notify_about(
                    "End of the work",
                    "The agent finished or stopped, or goes on after a limit.",
                    |about| &mut about.runs,
                ),
                self.notify_about(
                    "Only when you look at another app",
                    "Otherwise you also hear it while you use Rusty.",
                    |about| &mut about.only_in_background,
                ),
                SettingItem::new(
                    "Try it",
                    SettingField::render(move |_, _, _| try_out.clone()),
                )
                .layout(Axis::Vertical)
                .description("The first time, your system asks whether Rusty may show them."),
            ]),
        )
    }

    fn notify_about(
        &self,
        label: &'static str,
        description: &'static str,
        what: fn(&mut NotifyAbout) -> &mut bool,
    ) -> SettingItem {
        let (settings, shared) = (self.shared.settings.clone(), self.shared.clone());
        let field = SettingField::switch(
            move |cx| *what(&mut settings.read(cx).notifications.clone()),
            move |on, cx| {
                shared.change_settings(|settings| *what(&mut settings.notifications) = on, cx);
            },
        );
        SettingItem::new(label, field).description(description)
    }
}

/// Shows a notification, and why that does not work.
pub struct TryOut {
    notifications: Notifications,
    /// What came of it, for the user.
    result: Option<SharedString>,
}

impl TryOut {
    pub fn new(notifications: Notifications) -> Self {
        Self {
            notifications,
            result: None,
        }
    }

    fn try_out(&self, cx: &mut Context<Self>) {
        let notifications = self.notifications.clone();
        cx.spawn(async move |part, cx| {
            let result = match notifications.try_out().await {
                Ok(()) => "It was sent.".into(),
                Err(why) => why.into(),
            };
            let shown = part.update(cx, |part, cx| {
                part.result = Some(result);
                cx.notify();
            });
            // The tab may be closed already.
            drop(shown);
        })
        .detach();
    }
}

impl Render for TryOut {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let result = self.result.clone();
        let result = result.map(|result| {
            let id = "notification-result";
            quiet(result, cx).id(id).test_support()
        });
        v_flex()
            .items_start()
            .gap_2()
            .child(
                Button::new("try-notification")
                    .small()
                    .label("Send one")
                    .on_click(cx.listener(|part, _, _, cx| part.try_out(cx))),
            )
            .children(result)
    }
}
