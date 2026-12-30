//! The notifications of the Mac.
//!
//! macOS shows them only for an app, which `packaging/macos/make-app.sh` makes, and not for a program that `cargo run` starts.

use std::time::Duration;

use async_trait::async_trait;
use mac_usernotifications as mac;
use rusty_app::notifications::{Clicked, Notification, Notifier};

/// After this time a notification is old news, and is taken away. Without it the library would ask macOS twice a second whether it
/// is still there.
const OLD: Duration = Duration::from_secs(24 * 60 * 60);

/// See the module.
pub struct NotificationCenter;

#[async_trait]
impl Notifier for NotificationCenter {
    async fn show(&self, notification: Notification) -> Result<Clicked, String> {
        may_show().await?;
        let shown = mac::Notification::new()
            .id(&notification.id)
            .title(notification.title)
            .message(notification.text)
            .default_sound()
            .timeout(OLD)
            .send();
        let shown = shown.await.map_err(explained)?;
        Ok(Box::pin(async move {
            let response = shown.response().await;
            response.is_ok_and(|response| response.is_default_action())
        }))
    }

    async fn put_away(&self, id: &str) {
        mac::close_delivered(id).await;
    }
}

/// macOS asks the user only once. Afterwards this is quick.
async fn may_show() -> Result<(), String> {
    mac::check_bundle().map_err(explained)?;
    // It is an error, too, when the user said no.
    let problem = match mac::request_auth().await {
        Ok(true) => return Ok(()),
        Ok(false) => None,
        Err(problem) => Some(problem),
    };
    let settings = mac::get_notification_settings().await;
    let is_refused =
        settings.is_ok_and(|now| now.authorization_status == mac::AuthorizationStatus::Denied);
    if let (Some(_), false) = (problem, is_refused) {
        return Err(
            "macOS does not know this app yet. Put it into the folder Applications, and start it there."
                .into(),
        );
    }
    Err(
        "macOS does not show notifications of Rusty. You can allow them in the System Settings, under Notifications."
            .into(),
    )
}

fn explained(problem: mac::Error) -> String {
    match problem {
        mac::Error::NoBundleIdentifier => {
            "macOS shows notifications only for an app. Make it with packaging/macos/make-app.sh, and start that.".into()
        }
        problem => format!("The notification could not be shown: {problem}"),
    }
}
