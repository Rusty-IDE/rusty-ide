//! What a terminal shows at a moment, ready to be drawn.

use alacritty_terminal::{
    event::EventListener,
    grid::Dimensions,
    selection::SelectionRange,
    term::{
        cell::{self, Flags},
        color::Colors,
    },
    vte::ansi::{self, CursorShape},
    Term,
};

use super::Cell;

/// See the module.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Screen {
    /// The text of each line, in parts that look the same.
    pub lines: Vec<Vec<Run>>,
    /// `None` when it is hidden, or in a part that is not shown.
    pub cursor: Option<Cursor>,
    /// How many lines are below what is shown.
    pub below: usize,
    /// How many lines are above the last screen.
    pub history: usize,
}

/// Text that looks the same.
#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    pub text: String,
    pub column: usize,
    /// How many columns it takes.
    pub width: usize,
    /// Every letter takes one column. Otherwise it is one letter that may be wider, or has accents of its own.
    pub is_even: bool,
    pub style: Style,
}

/// How text looks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Style {
    pub color: Color,
    pub background: Color,
    pub is_bold: bool,
    pub is_italic: bool,
    pub is_dim: bool,
    pub is_underlined: bool,
    pub is_struck: bool,
    pub is_selected: bool,
}

/// A colour. The window knows how all but the last look.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Color {
    Text,
    Background,
    /// Black, red, green, yellow, blue, magenta, cyan and white, and then the same brighter.
    Basic(u8),
    Rgb(u8, u8, u8),
}

/// Where the next letter goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cursor {
    pub cell: Cell,
    pub shape: Shape,
}

/// See [`Cursor`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    Block,
    Line,
    Underline,
}

impl Screen {
    pub(super) fn of<T: EventListener>(term: &Term<T>) -> Self {
        let content = term.renderable_content();
        let below = content.display_offset;
        let mut lines = vec![Vec::new(); term.screen_lines()];
        for indexed in content.display_iter {
            let Some(at) = Cell::of(indexed.point, below) else {
                continue;
            };
            let is_selected = |range: SelectionRange| range.contains(indexed.point);
            let is_selected = content.selection.is_some_and(is_selected);
            if let Some(line) = lines.get_mut(at.line) {
                let style = Style::of(indexed.cell, content.colors);
                let style = Style {
                    is_selected,
                    ..style
                };
                add(line, at.column, indexed.cell, style);
            }
        }
        let cursor = Cell::of(content.cursor.point, below).zip(shape(content.cursor.shape));
        Self {
            lines,
            cursor: cursor.map(|(cell, shape)| Cursor { cell, shape }),
            below,
            history: term.history_size(),
        }
    }
}

fn shape(shape: CursorShape) -> Option<Shape> {
    match shape {
        CursorShape::Block | CursorShape::HollowBlock => Some(Shape::Block),
        CursorShape::Underline => Some(Shape::Underline),
        CursorShape::Beam => Some(Shape::Line),
        CursorShape::Hidden => None,
    }
}

/// Puts a letter behind a line.
fn add(line: &mut Vec<Run>, column: usize, cell: &cell::Cell, style: Style) {
    let spacers = Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER;
    if cell.flags.intersects(spacers) || is_nothing(cell, style) {
        return;
    }
    let is_wide = cell.flags.contains(Flags::WIDE_CHAR);
    let accents = cell.zerowidth().unwrap_or_default();
    let is_even = !is_wide && accents.is_empty();
    // A tab is one cell with a tab in it, and empty ones behind.
    let letter = if cell.c == '\t' { ' ' } else { cell.c };
    let last = line.last_mut().filter(|last| {
        let follows = last.column + last.width == column;
        follows && last.style == style && last.is_even && is_even
    });
    if let Some(last) = last {
        last.text.push(letter);
        last.width += 1;
        return;
    }
    line.push(Run {
        text: [letter].iter().chain(accents).collect(),
        column,
        width: if is_wide { 2 } else { 1 },
        is_even,
        style,
    });
}

/// Most of a screen is empty and costs no drawing.
fn is_nothing(cell: &cell::Cell, style: Style) -> bool {
    let is_plain = style.background == Color::Background && !style.is_selected;
    let has_line = style.is_underlined || style.is_struck;
    cell.c == ' ' && cell.zerowidth().is_none() && is_plain && !has_line
}

impl Style {
    fn of(cell: &cell::Cell, colors: &Colors) -> Self {
        let has = |flag| cell.flags.contains(flag);
        let (mut color, mut background) = (Color::of(cell.fg, colors), Color::of(cell.bg, colors));
        if has(Flags::INVERSE) {
            (color, background) = (background, color);
        }
        if has(Flags::HIDDEN) {
            color = background;
        }
        Self {
            color,
            background,
            is_bold: has(Flags::BOLD),
            is_italic: has(Flags::ITALIC),
            is_dim: has(Flags::DIM),
            is_underlined: cell.flags.intersects(Flags::ALL_UNDERLINES),
            is_struck: has(Flags::STRIKEOUT),
            is_selected: false,
        }
    }
}

impl Color {
    fn of(color: ansi::Color, changed: &Colors) -> Self {
        use ansi::NamedColor as Named;
        let place = match color {
            ansi::Color::Spec(rgb) => return Self::Rgb(rgb.r, rgb.g, rgb.b),
            ansi::Color::Indexed(place) => usize::from(place),
            ansi::Color::Named(name) => name as usize,
        };
        // Programs can give a place another colour.
        if let Some(rgb) = changed[place] {
            return Self::Rgb(rgb.r, rgb.g, rgb.b);
        }
        match (color, u8::try_from(place)) {
            (ansi::Color::Named(Named::Background), _) => Self::Background,
            (_, Ok(place)) => Self::numbered(place),
            (_, Err(_)) => Self::Text,
        }
    }

    /// The 256 colours that every terminal has: the basic ones, then a cube with 6 steps on each side, then greys.
    fn numbered(place: u8) -> Self {
        let step = |step: u8| if step == 0 { 0 } else { 55 + 40 * step };
        match place {
            0..=15 => Self::Basic(place),
            16..=231 => {
                let place = place - 16;
                Self::Rgb(step(place / 36), step(place / 6 % 6), step(place % 6))
            }
            232.. => {
                let grey = 8 + 10 * (place - 232);
                Self::Rgb(grey, grey, grey)
            }
        }
    }
}
