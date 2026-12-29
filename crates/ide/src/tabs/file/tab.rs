//! What a file is as a tab.

use gpui_kit::{
    component::{Icon, IconName},
    *,
};
use rusty_app::files::State;

use crate::{
    mountable::{Action, Mountable},
    shared::name_of,
    tabs::{self, Features, Tab},
};

use super::{FileTab, LOST};

impl Mountable for FileTab {
    fn title(&self, _: &App) -> SharedString {
        name_of(&self.path).into()
    }

    fn icon(&self) -> Icon {
        Icon::new(IconName::File)
    }

    fn actions(&self) -> Vec<Action<Self>> {
        vec![Action {
            label: "Copy path",
            icon: Icon::new(IconName::Copy),
            run: Self::copy_path,
        }]
    }
}

impl Tab for FileTab {
    fn features(&self, _: &App) -> Features {
        Features {
            can_duplicate: true,
            ..Features::default()
        }
    }

    fn state(&self, cx: &App) -> tabs::State {
        match self.shown.read(cx).state {
            State::Reading | State::Saved | State::ReadOnly(_) | State::NotShown(_) => {
                tabs::State::Quiet
            }
            State::Waits => tabs::State::Working,
            State::Conflict | State::Failed(_) => tabs::State::Asks,
        }
    }

    fn loses(&self, cx: &App) -> Option<&'static str> {
        let is_stuck = matches!(
            self.shown.read(cx).state,
            State::Conflict | State::Failed(_)
        );
        is_stuck.then_some(LOST)
    }

    fn shown(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // A link may lead out of the project, where nobody watches.
        self.editing.look();
        self.text.update(cx, |text, cx| text.focus(window, cx));
    }
}
