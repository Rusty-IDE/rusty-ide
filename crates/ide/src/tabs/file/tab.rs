//! What a file is as a tab.

use gpui_kit::{
    component::{Icon, IconName},
    *,
};

use crate::{
    mountable::{Action, Mountable},
    shared::name_of,
    tabs::{Features, Tab},
};

use super::FileTab;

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

    fn shown(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.read_again(window, cx);
    }
}
