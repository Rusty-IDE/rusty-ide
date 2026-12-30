//! Tells the user what happened in a chat while they do something else.
//!
//! # What it does
//! A chat says what happened, as an `Event`. When the user wants to know that, the system shows a [`Notification`]. A click on it
//! brings the user to the chat, and it goes away by itself when the user comes back to Rusty.
//!
//! # Why it is built this way
//! - It says only the name of the chat and what kind of thing happened. Others can read it on a locked screen, so it never has a
//!   command, a question or an answer in it. For the same reason nothing can be allowed in it.
//! - Each chat has one at most. A newer one takes its place.
//!
//! # Known weaknesses
//! When the system does not show notifications, the user hears it only when they try one in the settings.

use std::{future::Future, pin::Pin, sync::Arc, time::Duration};

use async_trait::async_trait;
use tokio::time::sleep;

use crate::{
    chats::{ChatId, Chats},
    saved::Saved,
    settings::Settings,
    state::SharedState,
    Threads,
};

/// A click also brings the user back to Rusty, and may be heard only after that.
const A_MOMENT: Duration = Duration::from_secs(2);

/// Shows notifications, in the way of the system.
#[async_trait]
pub trait Notifier: Send + Sync {
    /// Shows it, in place of the one with the same id. The user may be asked first. The error is for the user.
    async fn show(&self, notification: Notification) -> Result<Clicked, String>;

    /// Takes it away, if it is still there.
    async fn put_away(&self, id: &str);
}

/// Waits until the user clicks a notification. It is `false` when that cannot happen any more.
pub type Clicked = Pin<Box<dyn Future<Output = bool> + Send>>;

/// What the user reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notification {
    pub id: String,
    pub title: String,
    pub text: &'static str,
}

/// What can happen in a chat.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Event {
    NeedsPermission,
    Asks,
    Finished,
    /// It stopped by itself before the work was done.
    Stopped,
    LimitReached,
    /// It waited for a limit.
    GoesOn,
}

impl Event {
    fn in_words(self) -> &'static str {
        match self {
            Self::NeedsPermission => "The agent needs your permission.",
            Self::Asks => "The agent has a question.",
            Self::Finished => "The agent finished.",
            Self::Stopped => "The agent stopped before it was done.",
            Self::LimitReached => "The limit of the provider is reached.",
            Self::GoesOn => "The limit started again, and the agent goes on.",
        }
    }
}

/// See the module. Cheap to share.
#[derive(Clone)]
pub struct Notifications {
    pub notifier: Arc<dyn Notifier>,
    pub settings: Arc<dyn Saved<Settings>>,
    pub state: SharedState,
    pub threads: Threads,
}

impl Notifications {
    /// Shows one, so that the user sees whether they work. The error is for the user.
    pub async fn try_out(&self) -> Result<(), String> {
        let notifier = self.notifier.clone();
        let notification = Notification {
            id: "try-out".into(),
            title: "Rusty IDE".into(),
            text: "Notifications work.",
        };
        let shown = async move { notifier.show(notification).await.map(drop) };
        self.threads.run(shown).await
    }

    /// Something happened in a chat.
    pub(crate) fn tell(&self, event: Event, chat: ChatId, chats: Arc<dyn Chats>) {
        if !self.is_wanted(event) {
            return;
        }
        let this = self.clone();
        self.threads.start(async move {
            let notification = Notification {
                id: chat.0.to_string(),
                title: title(chat, chats.as_ref()).await,
                text: event.in_words(),
            };
            // It is not worth a problem in the window: the chat shows the same.
            if this.is_clicked(notification).await.unwrap_or(false) {
                this.state.change(|state| state.show_chat = Some(chat));
            }
        });
    }

    fn is_wanted(&self, event: Event) -> bool {
        let wanted = self.settings.now().notifications;
        let is_away = !self.state.now().is_in_front;
        let kind = match event {
            Event::NeedsPermission => wanted.permissions,
            Event::Asks => wanted.questions,
            Event::Finished | Event::Stopped | Event::LimitReached | Event::GoesOn => wanted.runs,
        };
        kind && (is_away || !wanted.only_in_background)
    }

    /// Shows it until the user clicks it or comes back.
    async fn is_clicked(&self, notification: Notification) -> Result<bool, String> {
        let id = notification.id.clone();
        let clicked = self.notifier.show(notification).await?;
        let put_away = async {
            self.user_comes_back().await;
            self.notifier.put_away(&id).await;
            sleep(A_MOMENT).await;
        };
        Ok(tokio::select! {
            clicked = clicked => clicked,
            () = put_away => false,
        })
    }

    async fn user_comes_back(&self) {
        let mut state = self.state.changes();
        // They fail only when nobody holds the state any more, and it is held here.
        drop(state.wait_for(|now| !now.is_in_front).await);
        drop(state.wait_for(|now| now.is_in_front).await);
    }
}

/// A chat whose first message was not sent has no name yet.
async fn title(chat: ChatId, chats: &dyn Chats) -> String {
    let saved = chats.list().await.unwrap_or_default();
    let saved = saved.into_iter().find(|saved| saved.id == chat);
    saved.map_or_else(|| "New chat".into(), |saved| saved.title)
}
