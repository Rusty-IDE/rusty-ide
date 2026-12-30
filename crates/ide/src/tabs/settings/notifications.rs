//! What the user hears about while they look at another app.

use gpui_kit::{
    component::{
        setting::{SettingField, SettingGroup, SettingItem, SettingPage},
        IconName,
    },
    *,
};
use rusty_app::{notifications::Notifications, settings::NotifyAbout};

use super::{attempt::Attempt, view::page, SettingsPage};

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

/// Shows a notification, or why that does not work.
pub(super) fn try_out(notifications: Notifications) -> Attempt {
    Attempt::new("try-notification", "Send one", move || {
        let notifications = notifications.clone();
        async move {
            let sent = notifications.try_out().await;
            sent.map_or_else(|why| why, |()| "It was sent.".into())
        }
    })
}
