//! What a panel of the sidebar is.

use gpui_kit::*;

use crate::{
    mountable::{AnyMountable, Mountable},
    tabs::What,
};

use super::Sidebar;

/// The user wants to see this in a tab. A panel opens nothing itself.
pub struct OpenTab(pub What);

/// Something that can be shown in the sidebar. This is what a panel adds to a [`Mountable`]. Its title and its actions are in
/// the line above it.
///
/// It is mounted when a project is opened, and unmounted with the project.
pub trait Panel: Mountable + EventEmitter<OpenTab> {
    /// What the button on the rail says.
    fn name(&self) -> &'static str;

    /// The agent may have changed something.
    fn read_again(&mut self, _: &mut Context<Self>) {}
}

/// A [`Panel`] of any kind, as the [`Sidebar`] sees it. Every `Entity` of one is one.
pub trait AnyPanel: AnyMountable {
    fn name(&self, cx: &App) -> &'static str;
    fn read_again(&self, cx: &mut App);
    /// Passes on what the user wants, and draws the sidebar again when something of the panel changes.
    fn follow(&self, cx: &mut Context<Sidebar>) -> [Subscription; 2];
}

impl<T: Panel> AnyPanel for Entity<T> {
    fn name(&self, cx: &App) -> &'static str {
        self.read(cx).name()
    }

    fn read_again(&self, cx: &mut App) {
        self.update(cx, |panel, cx| panel.read_again(cx));
    }

    fn follow(&self, cx: &mut Context<Sidebar>) -> [Subscription; 2] {
        [
            cx.subscribe(self, |_, _, wanted: &OpenTab, cx| {
                cx.emit(OpenTab(wanted.0.clone()));
            }),
            cx.observe(self, |_, _, cx| cx.notify()),
        ]
    }
}
