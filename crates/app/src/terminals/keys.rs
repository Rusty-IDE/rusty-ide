//! What programs in a terminal get for a key. These are the codes of xterm, which every program knows.

use alacritty_terminal::term::TermMode;

/// A key that was pressed. The names are those of GPUI, such as `a`, `up` or `f5`.
#[derive(Debug, Clone, Copy, Default)]
pub struct Key<'a> {
    pub name: &'a str,
    pub shift: bool,
    pub alt: bool,
    pub control: bool,
}

impl Key<'_> {
    /// `None` for a key that types text, or one that a terminal does not know.
    pub(super) fn bytes(&self, mode: TermMode) -> Option<Vec<u8>> {
        let moves = self.moves(mode).or_else(|| self.function());
        moves.or_else(|| self.simple()).or_else(|| self.letter())
    }

    /// The keys that move something.
    fn moves(&self, mode: TermMode) -> Option<Vec<u8>> {
        let code = match self.name {
            "up" => 'A',
            "down" => 'B',
            "right" => 'C',
            "left" => 'D',
            "home" => 'H',
            "end" => 'F',
            _ => return None,
        };
        let only_alt = self.alt && !self.shift && !self.control;
        let keys = match (self.name, self.held()) {
            // Shells go by words with these.
            ("left", _) if only_alt => "\x1bb".into(),
            ("right", _) if only_alt => "\x1bf".into(),
            (_, 1) if mode.contains(TermMode::APP_CURSOR) => format!("\x1bO{code}"),
            (_, 1) => format!("\x1b[{code}"),
            (_, held) => format!("\x1b[1;{held}{code}"),
        };
        Some(keys.into_bytes())
    }

    /// The keys with a number, and `F1` to `F12`.
    fn function(&self) -> Option<Vec<u8>> {
        let number = match self.name {
            "insert" => 2,
            "delete" => 3,
            "pageup" => 5,
            "pagedown" => 6,
            "f1" => 11,
            "f2" => 12,
            "f3" => 13,
            "f4" => 14,
            "f5" => 15,
            "f6" => 17,
            "f7" => 18,
            "f8" => 19,
            "f9" => 20,
            "f10" => 21,
            "f11" => 23,
            "f12" => 24,
            _ => return None,
        };
        let keys = match (number, self.held()) {
            // The first four are older than the others.
            (11..=14, held) => {
                let code = char::from(b'P' + (number - 11));
                if held == 1 {
                    format!("\x1bO{code}")
                } else {
                    format!("\x1b[1;{held}{code}")
                }
            }
            (_, 1) => format!("\x1b[{number}~"),
            (_, held) => format!("\x1b[{number};{held}~"),
        };
        Some(keys.into_bytes())
    }

    fn simple(&self) -> Option<Vec<u8>> {
        let code: &[u8] = match self.name {
            "enter" => b"\r",
            "tab" if self.shift => b"\x1b[Z",
            "tab" => b"\t",
            "escape" => b"\x1b",
            "backspace" if self.control => b"\x08",
            "backspace" => b"\x7f",
            "space" if self.control => b"\0",
            _ => return None,
        };
        Some(self.after_escape(code.into()))
    }

    /// A letter with `ctrl` or `alt`.
    fn letter(&self) -> Option<Vec<u8>> {
        let mut letters = self.name.chars();
        let letter = match self.name {
            "space" => ' ',
            _ => letters.next().filter(|_| letters.next().is_none())?,
        };
        if self.control {
            let code = match letter {
                'a'..='z' | '[' | '\\' | ']' | '^' | '_' => letter as u8 & 0x1f,
                '@' | '2' => 0,
                '/' | '-' => 0x1f,
                _ => return None,
            };
            return Some(self.after_escape(vec![code]));
        }
        let letter = if self.shift {
            letter.to_ascii_uppercase()
        } else {
            letter
        };
        self.alt
            .then(|| self.after_escape(letter.to_string().into_bytes()))
    }

    /// Programs see `alt` as an escape before the key.
    fn after_escape(&self, code: Vec<u8>) -> Vec<u8> {
        if self.alt {
            [b"\x1b".to_vec(), code].concat()
        } else {
            code
        }
    }

    /// The number for `shift`, `alt` and `ctrl`. It is 1 for none.
    fn held(&self) -> u8 {
        1 + u8::from(self.shift) + 2 * u8::from(self.alt) + 4 * u8::from(self.control)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typed(key: Key<'_>, mode: TermMode) -> Option<String> {
        let bytes = key.bytes(mode);
        bytes.map(|bytes| String::from_utf8(bytes).unwrap())
    }

    #[test]
    fn keys_are_those_of_xterm() {
        let plain = |name| Key {
            name,
            ..Key::default()
        };
        let control = |name| Key {
            control: true,
            ..plain(name)
        };
        let alt = |name| Key {
            alt: true,
            ..plain(name)
        };
        let keys = [
            (plain("up"), "\x1b[A"),
            (control("up"), "\x1b[1;5A"),
            (alt("left"), "\x1bb"),
            (plain("f1"), "\x1bOP"),
            (plain("f5"), "\x1b[15~"),
            (control("delete"), "\x1b[3;5~"),
            (plain("enter"), "\r"),
            (control("c"), "\x03"),
            (control("space"), "\0"),
            (alt("d"), "\x1bd"),
            (alt("backspace"), "\x1b\x7f"),
        ];
        for (key, wanted) in keys {
            let found = typed(key, TermMode::NONE);
            assert_eq!(found.as_deref(), Some(wanted), "{key:?}");
        }
        let in_program = typed(plain("up"), TermMode::APP_CURSOR);
        assert_eq!(in_program.as_deref(), Some("\x1bOA"));
        assert_eq!(typed(plain("a"), TermMode::NONE), None, "it types text");
    }
}
