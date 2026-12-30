//! Draws the sides, and remembers how wide they are.

use gpui_kit::{
    component::{
        resizable::{h_resizable, resizable_panel, ResizablePanel},
        ActiveTheme as _,
    },
    prelude::FluentBuilder as _,
    TestSupportExt as _, *,
};

use crate::CloseTab;

use super::{Side, Sides};

/// A side cannot be made narrower.
const NARROWEST: Pixels = px(240.);

impl Sides {
    fn draw_side(&self, side: Side, cx: &mut Context<Self>) -> ResizablePanel {
        let is_split = self.is_split(cx);
        let color = if self.in_use == side {
            cx.theme().primary
        } else {
            transparent_black()
        };
        let name = match side {
            Side::Left => "left-side",
            Side::Right => "right-side",
        };
        let tabs = div()
            .id(name)
            .test_support()
            .size_full()
            .when(is_split, |tabs| tabs.border_t_2().border_color(color))
            .capture_any_mouse_down(cx.listener(move |sides, _, _, cx| sides.use_side(side, cx)))
            .child(self.tabs(side).clone());
        // Without any tab, the left one says what to do.
        let is_alone = side == Side::Left && self.is_empty(Side::Right, cx);
        resizable_panel()
            .size_range(NARROWEST..Pixels::MAX)
            .visible(is_alone || !self.is_empty(side, cx))
            .child(tabs)
    }

    /// Saves how much of the place the right side has.
    fn remember_edge(&self, cx: &App) {
        let edge = self.edge.read(cx);
        let Some(right) = edge.sizes().get(1) else {
            return;
        };
        let (share, memory) = (*right / edge.container_size(), self.memory.clone());
        cx.background_spawn(async move {
            // Nobody misses it when it cannot be saved.
            drop(memory.change(Box::new(|memory| memory.right_side = Some(share))));
        })
        .detach();
    }
}

impl Render for Sides {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let share = self.memory.now().right_side.unwrap_or(0.5);
        let width = self.edge.read(cx).container_size() * share.clamp(0.1, 0.9);
        let sides = cx.entity();
        div()
            .size_full()
            // Before the tab that has the keys hears it. That one may be on the other side.
            .capture_action(cx.listener(|sides, _: &CloseTab, window, cx| {
                cx.stop_propagation();
                sides.close_in_front(window, cx);
            }))
            .child(
                h_resizable("sides")
                    .with_state(&self.edge)
                    .child(self.draw_side(Side::Left, cx))
                    .child(self.draw_side(Side::Right, cx).size(width))
                    .on_resize(move |_, _, cx| sides.read(cx).remember_edge(cx)),
            )
    }
}
