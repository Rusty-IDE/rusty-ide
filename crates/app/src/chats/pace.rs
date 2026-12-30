//! Holds a run, lets it go on, and stops it.

use super::{Conversation, Steer};

/// Whether the agent works, for the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pace {
    Quiet,
    Working,
    /// It ends the current step, and holds then.
    Pausing,
    /// It holds until the user lets it go on.
    Paused,
}

impl Conversation {
    /// Stops the agent. The end is heard a little later.
    pub fn stop(&mut self) {
        self.steer(Steer::Stop);
    }

    /// Lets the agent end its current step, and holds it then.
    pub fn pause(&mut self) {
        self.pace = Pace::Pausing;
        self.steer(Steer::Pause);
    }

    /// Lets the agent go on.
    pub fn go_on(&mut self) {
        self.pace = Pace::Working;
        self.steer(Steer::GoOn);
    }

    /// A run needs a moment to start. What the user wants until then is done as soon as it is there, and stopping counts most.
    pub(super) fn steer(&mut self, how: Steer) {
        if self.is_started {
            self.chats.steer(self.id, how);
        } else if self.early != Some(Steer::Stop) {
            self.early = Some(how);
        }
    }
}
