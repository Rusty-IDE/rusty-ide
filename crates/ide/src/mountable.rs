//! What a tab and a panel have in common.
//!
//! [`Mountable`] is what each of them fills in. [`Tab`](crate::tabs::Tab) and [`Panel`](crate::sidebar::Panel) add what is
//! only true for their place.
//!
//! A place holds many kinds at once, so it needs them without their type. That is what [`AnyMountable`] is for: every `Entity`
//! of a [`Mountable`] is one, and passes everything on.

use std::rc::Rc;

use gpui_kit::{component::Icon, *};

/// Something that can be shown in a place of the window.
///
/// It is dropped when it is closed. While something else is shown it is not drawn, but keeps its state and goes on working.
pub trait Mountable: Render + Sized {
    fn title(&self, cx: &App) -> SharedString;

    fn icon(&self) -> Icon;

    /// What only this kind can do.
    fn actions(&self) -> Vec<Action<Self>> {
        Vec::new()
    }

    /// It was put in its place.
    fn mount(&mut self, _: &mut Window, _: &mut Context<Self>) {}

    /// It is taken away.
    fn unmount(&mut self, _: &mut Window, _: &mut Context<Self>) {}
}

/// Something a [`Mountable`] can do.
pub struct Action<T: 'static> {
    pub label: &'static str,
    pub icon: Icon,
    pub run: fn(&mut T, &mut Window, &mut Context<T>),
}

/// Runs an [`struct@Action`] on what it belongs to.
pub type Run = Rc<dyn Fn(&mut Window, &mut App)>;

/// An [`struct@Action`] together with what it belongs to.
pub struct AnyAction {
    pub label: &'static str,
    pub icon: Icon,
    pub run: Run,
}

/// See the module.
pub trait AnyMountable {
    fn view(&self) -> AnyView;
    fn title(&self, cx: &App) -> SharedString;
    fn icon(&self, cx: &App) -> Icon;
    fn actions(&self, cx: &App) -> Vec<AnyAction>;
    fn mount(&self, window: &mut Window, cx: &mut App);
    fn unmount(&self, window: &mut Window, cx: &mut App);
}

impl<T: Mountable> AnyMountable for Entity<T> {
    fn view(&self) -> AnyView {
        self.clone().into()
    }

    fn title(&self, cx: &App) -> SharedString {
        self.read(cx).title(cx)
    }

    fn icon(&self, cx: &App) -> Icon {
        self.read(cx).icon()
    }

    fn actions(&self, cx: &App) -> Vec<AnyAction> {
        let actions = self.read(cx).actions().into_iter();
        let actions = actions.map(|action| {
            let whose = self.clone();
            AnyAction {
                label: action.label,
                icon: action.icon,
                run: Rc::new(move |window, cx| {
                    whose.update(cx, |whose, cx| (action.run)(whose, window, cx));
                }),
            }
        });
        actions.collect()
    }

    fn mount(&self, window: &mut Window, cx: &mut App) {
        self.update(cx, |this, cx| this.mount(window, cx));
    }

    fn unmount(&self, window: &mut Window, cx: &mut App) {
        self.update(cx, |this, cx| this.unmount(window, cx));
    }
}
