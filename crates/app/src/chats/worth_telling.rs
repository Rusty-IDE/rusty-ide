//! What of a chat the user wants to hear about while they do something else.

use rusty_core::protocol::RunOutcome;

use crate::notifications::Event;

use super::{user::Reply, Conversation, News};

impl Conversation {
    pub(super) fn notify(&self, event: Event) {
        self.notifications.tell(event, self.id, self.chats.clone());
    }
}

/// When a chat goes on after a limit, `limit.rs` tells it: the user may have changed their mind.
pub(super) fn worth_telling(news: &News) -> Option<Event> {
    match news {
        News::Asked(request) => {
            let mut replies = request.ask().choices.iter().map(|choice| &choice.reply);
            let is_permission = replies.any(|reply| matches!(reply, Reply::Approval(_)));
            Some(if is_permission {
                Event::NeedsPermission
            } else {
                Event::Asks
            })
        }
        News::NotStarted(_) => Some(Event::Stopped),
        News::Over(outcome, _) => match outcome {
            RunOutcome::Completed { .. } => Some(Event::Finished),
            // The user did it.
            RunOutcome::Cancelled => None,
            RunOutcome::UsedUp { .. } => Some(Event::LimitReached),
            RunOutcome::LimitReached(_)
            | RunOutcome::Stopped(_)
            | RunOutcome::Failed(_)
            | RunOutcome::Interrupted => Some(Event::Stopped),
        },
        _ => None,
    }
}
