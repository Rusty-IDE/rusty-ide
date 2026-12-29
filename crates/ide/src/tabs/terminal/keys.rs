//! The keys in a terminal.
//!
//! Letters come through [`EntityInputHandler`], as in every text field, so that accents and input methods work. All other keys go
//! to the program, except those below.

use std::ops::Range;

use gpui_kit::*;
use rusty_app::terminals::Key;

use super::TerminalTab;

actions!(terminal, [Copy, Paste, Clear, Search, Tab, TabBack]);

pub(super) const CONTEXT: &str = "Terminal";

/// `cmd` is for a Mac. Elsewhere `ctrl` belongs to the program, so `shift` is held, too.
pub fn bind_keys(cx: &mut App) {
    let here = Some(CONTEXT);
    cx.bind_keys([
        KeyBinding::new("cmd-c", Copy, here),
        KeyBinding::new("ctrl-shift-c", Copy, here),
        KeyBinding::new("cmd-v", Paste, here),
        KeyBinding::new("ctrl-shift-v", Paste, here),
        KeyBinding::new("cmd-k", Clear, here),
        KeyBinding::new("ctrl-shift-k", Clear, here),
        KeyBinding::new("cmd-f", Search, here),
        KeyBinding::new("ctrl-shift-f", Search, here),
        // Otherwise the window goes to the next field.
        KeyBinding::new("tab", Tab, here),
        KeyBinding::new("shift-tab", TabBack, here),
    ]);
}

impl TerminalTab {
    pub(super) fn with_keys(root: Stateful<Div>, cx: &Context<Self>) -> Stateful<Div> {
        root.on_action(cx.listener(|tab, _: &Copy, _, cx| tab.copy(cx)))
            .on_action(cx.listener(|tab, _: &Paste, _, cx| tab.paste_copied(cx)))
            .on_action(cx.listener(|tab, _: &Clear, window, cx| tab.clear(window, cx)))
            .on_action(cx.listener(|tab, _: &Search, window, cx| tab.open_find(window, cx)))
            .on_action(cx.listener(|tab, _: &Tab, _, _| tab.press_tab(Key::default())))
            .on_action(cx.listener(|tab, _: &TabBack, _, _| {
                tab.press_tab(Key {
                    shift: true,
                    ..Key::default()
                });
            }))
            .on_key_down(cx.listener(Self::pressed))
    }

    fn press_tab(&self, held: Key<'static>) {
        if let Some(terminal) = &self.terminal {
            terminal.press(&Key {
                name: "tab",
                ..held
            });
        }
    }

    fn pressed(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let (name, held) = (&event.keystroke.key, event.keystroke.modifiers);
        // An input method uses the keys itself until it is done, and `cmd` is for the app.
        if !self.unfinished.is_empty() || held.platform {
            return;
        }
        let is_letter = name.chars().count() == 1;
        let types_letters = !self.shared.settings.read(cx).terminal.option_is_alt;
        let key = Key {
            name,
            shift: held.shift,
            alt: held.alt && !(is_letter && types_letters),
            control: held.control,
        };
        let terminal = self.terminal.as_ref();
        if terminal.is_some_and(|terminal| terminal.press(&key)) {
            cx.stop_propagation();
        }
    }
}

/// The terminal holds no text that could be changed. So there is only what is typed now.
impl EntityInputHandler for TerminalTab {
    fn text_for_range(
        &mut self,
        _: Range<usize>,
        _: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        None
    }

    #[allow(clippy::fn_params_excessive_bools, reason = "GPUI wants it so")]
    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: 0..0,
            reversed: false,
        })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        let length = self.unfinished.encode_utf16().count();
        (length > 0).then_some(0..length)
    }

    fn unmark_text(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.unfinished.clear();
        cx.notify();
    }

    fn replace_text_in_range(
        &mut self,
        _: Option<Range<usize>>,
        text: &str,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.unfinished.clear();
        self.is_used = true;
        if let Some(terminal) = &self.terminal {
            terminal.write(text);
        }
        cx.notify();
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        _: Option<Range<usize>>,
        text: &str,
        _: Option<Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.unfinished = text.into();
        cx.notify();
    }

    /// The list of an input method opens there.
    fn bounds_for_range(
        &mut self,
        _: Range<usize>,
        _: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let cursor = self.terminal.as_ref()?.screen().cursor?.cell;
        let grid = self.grid?;
        Some(Bounds::new(
            grid.place(cursor.line, cursor.column),
            grid.cell,
        ))
    }

    fn character_index_for_point(
        &mut self,
        _: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        None
    }
}
