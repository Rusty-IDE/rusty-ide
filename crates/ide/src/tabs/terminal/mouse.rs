//! The mouse in a terminal. A program that asks for it gets it. With `shift` it always selects text.

use gpui_kit::*;
use rusty_app::terminals::{Button, Cell, Mouse, Select, Side};

use super::{draw::Grid, OpenLink, TerminalTab};

impl TerminalTab {
    pub(super) fn with_mouse(root: Stateful<Div>, cx: &Context<Self>) -> Stateful<Div> {
        let buttons = [MouseButton::Left, MouseButton::Middle, MouseButton::Right];
        buttons
            .into_iter()
            .fold(root, |root, button| {
                root.on_mouse_down(button, cx.listener(Self::pressed_button))
                    .on_mouse_up(button, cx.listener(Self::released_button))
            })
            .on_mouse_move(cx.listener(Self::moved))
            .on_scroll(cx.listener(Self::wheel))
    }

    fn pressed_button(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.focus.focus(window, cx);
        let Some(((terminal, (cell, side)), button)) =
            self.at(event.position).zip(button(event.button))
        else {
            return;
        };
        let is_left = button == Button::Left;
        if is_left && event.modifiers.secondary(cx) {
            if let Some(link) = terminal.link(cell) {
                cx.emit(OpenLink(link));
            }
            return;
        }
        let is_ours = event.modifiers.shift;
        if (!is_ours && terminal.mouse(&Mouse::Pressed(button, cell))) || !is_left {
            return;
        }
        let what = match event.click_count {
            1 => Select::Letters,
            2 => Select::Words,
            _ => Select::Lines,
        };
        terminal.select(cell, side, what);
        cx.notify();
    }

    fn released_button(&mut self, event: &MouseUpEvent, _: &mut Window, _: &mut Context<Self>) {
        let at = self.at(event.position).zip(button(event.button));
        if let Some(((terminal, (cell, _)), button)) = at {
            if !event.modifiers.shift {
                terminal.mouse(&Mouse::Released(button, cell));
            }
        }
    }

    fn moved(&mut self, event: &MouseMoveEvent, _: &mut Window, cx: &mut Context<Self>) {
        let Some((terminal, (cell, side))) = self.at(event.position) else {
            return;
        };
        let button = event.pressed_button.and_then(button);
        let is_ours = event.modifiers.shift;
        if !is_ours && terminal.mouse(&Mouse::Moved(button, cell)) {
            return;
        }
        if button == Some(Button::Left) {
            terminal.select_to(cell, side);
            cx.notify();
        }
    }

    fn wheel(&mut self, event: &ScrollEvent, _: &mut Window, cx: &mut Context<Self>) {
        let Some(grid) = self.grid else {
            return;
        };
        let height = grid.cell.height;
        // A touchpad scrolls less than a line at a time.
        let all = self.scrolled + event.delta.pixel_delta(height).y;
        let lines = (all / height).trunc();
        self.scrolled = all - height * lines;
        let Some((terminal, (cell, _))) = self.at(event.position) else {
            return;
        };
        let up = lines > 0.;
        for _ in 0..lines.abs() as usize {
            let (mouse, line) = if up {
                (Mouse::WheelUp(cell), 1)
            } else {
                (Mouse::WheelDown(cell), -1)
            };
            if event.modifiers.shift || !terminal.mouse(&mouse) {
                terminal.scroll(line);
            }
        }
        cx.notify();
    }

    /// The terminal, and which letter is there.
    fn at(&self, place: Point<Pixels>) -> Option<(&rusty_app::terminals::Terminal, (Cell, Side))> {
        self.terminal
            .as_ref()
            .zip(self.grid.map(|grid| cell(&grid, place)))
    }
}

/// The letter, and on which half of it. Beside the letters it is the nearest one.
fn cell(grid: &Grid, place: Point<Pixels>) -> (Cell, Side) {
    let inside = place - grid.origin;
    let (column, line) = (
        (inside.x / grid.cell.width).max(0.),
        (inside.y / grid.cell.height).max(0.),
    );
    let side = if column.fract() < 0.5 {
        Side::Left
    } else {
        Side::Right
    };
    let last = |all: u16| usize::from(all).saturating_sub(1);
    let cell = Cell {
        line: (line as usize).min(last(grid.size.lines)),
        column: (column as usize).min(last(grid.size.columns)),
    };
    (cell, side)
}

fn button(button: MouseButton) -> Option<Button> {
    match button {
        MouseButton::Left => Some(Button::Left),
        MouseButton::Middle => Some(Button::Middle),
        MouseButton::Right => Some(Button::Right),
        MouseButton::Navigate(_) => None,
    }
}
