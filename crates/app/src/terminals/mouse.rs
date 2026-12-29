//! What programs in a terminal get for the mouse. Only those that ask for it get anything.

use alacritty_terminal::term::TermMode;

use super::Cell;

/// What the user did with the mouse.
#[derive(Debug, Clone, Copy)]
pub enum Mouse {
    Pressed(Button, Cell),
    Released(Button, Cell),
    /// With a button held, or without one.
    Moved(Option<Button>, Cell),
    /// One line up.
    WheelUp(Cell),
    /// One line down.
    WheelDown(Cell),
}

/// See [`Mouse`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Left,
    Middle,
    Right,
}

impl Mouse {
    pub(super) fn bytes(self, mode: TermMode) -> Option<Vec<u8>> {
        if let Some(key) = self.wheel_as_key(mode) {
            return Some(key.into());
        }
        let wanted = match self {
            Self::Moved(None, _) => TermMode::MOUSE_MOTION,
            Self::Moved(Some(_), _) => TermMode::MOUSE_MOTION | TermMode::MOUSE_DRAG,
            _ => TermMode::MOUSE_MODE,
        };
        if !mode.intersects(wanted) {
            return None;
        }
        let (code, cell) = self.code();
        let (column, line) = (cell.column + 1, cell.line + 1);
        if mode.contains(TermMode::SGR_MOUSE) {
            let end = if matches!(self, Self::Released(..)) {
                'm'
            } else {
                'M'
            };
            return Some(format!("\x1b[<{code};{column};{line}{end}").into_bytes());
        }
        // The old way cannot say which button it was, or a place far away.
        let code = if matches!(self, Self::Released(..)) {
            3
        } else {
            code
        };
        let far = |place: usize| u8::try_from(place + 32).ok();
        let place = [32 + code, far(column)?, far(line)?];
        Some([b"\x1b[M".as_slice(), &place].concat())
    }

    /// Programs such as `less` fill the screen but know no mouse. They scroll with the keys.
    fn wheel_as_key(self, mode: TermMode) -> Option<&'static [u8]> {
        let wants_keys = mode.contains(TermMode::ALT_SCREEN | TermMode::ALTERNATE_SCROLL);
        if !wants_keys || mode.intersects(TermMode::MOUSE_MODE) {
            return None;
        }
        match self {
            Self::WheelUp(_) => Some(b"\x1bOA"),
            Self::WheelDown(_) => Some(b"\x1bOB"),
            _ => None,
        }
    }

    fn code(self) -> (u8, Cell) {
        match self {
            Self::Pressed(button, cell) | Self::Released(button, cell) => (button as u8, cell),
            Self::Moved(Some(button), cell) => (32 + button as u8, cell),
            Self::Moved(None, cell) => (35, cell),
            Self::WheelUp(cell) => (64, cell),
            Self::WheelDown(cell) => (65, cell),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_programs_that_ask_hear_of_the_mouse() {
        let cell = Cell { line: 1, column: 4 };
        let press = Mouse::Pressed(Button::Right, cell);
        assert_eq!(press.bytes(TermMode::NONE), None);
        let modern = TermMode::MOUSE_REPORT_CLICK | TermMode::SGR_MOUSE;
        assert_eq!(press.bytes(modern).unwrap(), b"\x1b[<2;5;2M");
        let released = Mouse::Released(Button::Right, cell);
        assert_eq!(released.bytes(modern).unwrap(), b"\x1b[<2;5;2m");
        let old = TermMode::MOUSE_REPORT_CLICK;
        assert_eq!(released.bytes(old).unwrap(), b"\x1b[M#%\"");
        assert_eq!(Mouse::Moved(None, cell).bytes(modern), None);
        let pager = TermMode::ALT_SCREEN | TermMode::ALTERNATE_SCROLL;
        assert_eq!(Mouse::WheelUp(cell).bytes(pager).unwrap(), b"\x1bOA");
    }
}
