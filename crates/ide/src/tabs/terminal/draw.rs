//! Draws the letters of a terminal.

use gpui_kit::{component::ActiveTheme as _, *};
use rusty_app::terminals::{Color, Cursor, Run, Shape, Size as Cells, Style, Terminal};

use super::TerminalTab;

/// Where the letters are.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Grid {
    pub origin: Point<Pixels>,
    /// How large one letter is.
    pub cell: Size<Pixels>,
    /// How many there are.
    pub size: Cells,
}

/// What is ready to be painted.
pub(super) struct Drawing {
    grid: Grid,
    /// Behind the letters.
    backgrounds: Vec<PaintQuad>,
    letters: Vec<(Point<Pixels>, ShapedLine)>,
    cursor: Option<PaintQuad>,
}

impl Grid {
    /// As many letters as there is room for.
    fn in_bounds(bounds: Bounds<Pixels>, window: &Window, cx: &App) -> Self {
        let cell = letter_size(window, cx);
        let fits = |room: Pixels, one: Pixels| (room / one).floor().clamp(2., 1000.) as u16;
        Self {
            origin: bounds.origin,
            cell,
            size: Cells {
                columns: fits(bounds.size.width, cell.width),
                lines: fits(bounds.size.height, cell.height),
            },
        }
    }

    pub fn place(&self, line: usize, column: usize) -> Point<Pixels> {
        let place = point(self.cell.width * column, self.cell.height * line);
        self.origin + place
    }

    fn bounds(&self, line: usize, column: usize, width: usize) -> Bounds<Pixels> {
        let size = gpui_kit::size(self.cell.width * width, self.cell.height);
        Bounds::new(self.place(line, column), size)
    }
}

/// How much room one letter has. All have the same.
pub fn letter_size(window: &Window, cx: &App) -> Size<Pixels> {
    let theme = cx.theme();
    let size = theme.mono_font_size;
    let text = window.text_system();
    let font = text.resolve_font(&font(theme.mono_font_family.clone()));
    let width = text.ch_advance(font, size).unwrap_or(size * 0.6);
    // Whole pixels, so that lines drawn with letters have no gaps.
    gpui_kit::size(width, (size * 1.3).round())
}

/// The whole terminal, as large as there is room.
pub(super) fn letters(tab: &Entity<TerminalTab>) -> impl IntoElement {
    let (prepares, paints) = (tab.clone(), tab.clone());
    canvas(
        move |bounds, window, cx| {
            let grid = Grid::in_bounds(bounds, window, cx);
            prepares.update(cx, |tab, cx| tab.fit(grid, cx));
            Drawing::prepare(prepares.read(cx), grid, window, cx)
        },
        move |bounds, drawing, window, cx| {
            let focus = paints.read(cx).focus.clone();
            let input = ElementInputHandler::new(bounds, paints);
            window.handle_input(&focus, input, cx);
            let mask = ContentMask { bounds };
            window.with_content_mask(Some(mask), |window| drawing.paint(window, cx));
        },
    )
    .size_full()
}

impl Drawing {
    fn prepare(tab: &TerminalTab, grid: Grid, window: &Window, cx: &App) -> Self {
        let screen = tab.terminal.as_ref().map(Terminal::screen);
        let screen = screen.unwrap_or_default();
        let mut drawing = Self {
            grid,
            backgrounds: Vec::new(),
            letters: Vec::new(),
            cursor: None,
        };
        for (line, runs) in screen.lines.iter().enumerate() {
            for run in runs {
                drawing.add(line, run, window, cx);
            }
        }
        if let Some(cursor) = screen.cursor {
            // The outline says that the keys go somewhere else.
            drawing.cursor = Some(if tab.focus.is_focused(window) {
                draw_cursor(&grid, cursor, cx)
            } else {
                let bounds = grid.bounds(cursor.cell.line, cursor.cell.column, 1);
                outline(bounds, cx.theme().caret, BorderStyle::Solid)
            });
            drawing.add_unfinished(cursor, &tab.unfinished, window, cx);
        }
        drawing
    }

    fn add(&mut self, line: usize, run: &Run, window: &Window, cx: &App) {
        let bounds = self.grid.bounds(line, run.column, run.width);
        let theme = cx.theme();
        if run.style.background != Color::Background {
            let background = color(run.style.background, cx);
            self.backgrounds.push(fill(bounds, background));
        }
        if run.style.is_selected {
            self.backgrounds.push(fill(bounds, theme.selection));
        }
        let letters = SharedString::from(run.text.clone());
        let looks = TextRun {
            len: letters.len(),
            ..look(run.style, cx)
        };
        let each = run.is_even.then_some(self.grid.cell.width);
        let text = window.text_system();
        let shaped = text.shape_line(letters, theme.mono_font_size, &[looks], each);
        self.letters.push((bounds.origin, shaped));
    }

    /// What an input method shows until the user is done with it.
    fn add_unfinished(&mut self, cursor: Cursor, text: &str, window: &Window, cx: &App) {
        if text.is_empty() {
            return;
        }
        let run = Run {
            text: text.into(),
            column: cursor.cell.column,
            width: text.chars().count(),
            is_even: false,
            style: Style {
                color: Color::Text,
                background: Color::Background,
                is_bold: false,
                is_italic: false,
                is_dim: false,
                is_underlined: true,
                is_struck: false,
                is_selected: false,
            },
        };
        self.add(cursor.cell.line, &run, window, cx);
    }

    fn paint(self, window: &mut Window, cx: &mut App) {
        for quad in self.backgrounds.into_iter().chain(self.cursor) {
            window.paint_quad(quad);
        }
        let height = self.grid.cell.height;
        for (place, line) in self.letters {
            // A letter that cannot be drawn is missing, and the others are still there.
            line.paint(place, height, TextAlign::Left, None, window, cx)
                .ok();
        }
    }
}

fn draw_cursor(grid: &Grid, cursor: Cursor, cx: &App) -> PaintQuad {
    let mut bounds = grid.bounds(cursor.cell.line, cursor.cell.column, 1);
    let color = cx.theme().caret;
    let thin = px(2.);
    match cursor.shape {
        // The letter in it can still be read.
        Shape::Block => return fill(bounds, color.opacity(0.5)),
        Shape::Line => bounds.size.width = thin,
        Shape::Underline => {
            bounds.origin.y += bounds.size.height - thin;
            bounds.size.height = thin;
        }
    }
    fill(bounds, color)
}

/// How a letter looks. The length is still missing.
fn look(style: Style, cx: &App) -> TextRun {
    let mut font = font(cx.theme().mono_font_family.clone());
    if style.is_bold {
        font.weight = FontWeight::BOLD;
    }
    if style.is_italic {
        font.style = FontStyle::Italic;
    }
    let full = color(style.color, cx);
    let line = px(1.);
    TextRun {
        len: 0,
        font,
        color: if style.is_dim {
            full.opacity(0.6)
        } else {
            full
        },
        background_color: None,
        underline: style.is_underlined.then_some(UnderlineStyle {
            thickness: line,
            ..Default::default()
        }),
        strikethrough: style.is_struck.then_some(StrikethroughStyle {
            thickness: line,
            ..Default::default()
        }),
    }
}

/// The basic colours are those of the theme, so that they can be read on its background.
fn color(color: Color, cx: &App) -> Hsla {
    let theme = cx.theme();
    match color {
        Color::Text => theme.foreground,
        Color::Background => theme.background,
        Color::Rgb(red, green, blue) => rgb(u32::from_be_bytes([0, red, green, blue])).into(),
        Color::Basic(place) => match place {
            0 => theme.muted,
            1 => theme.red,
            2 => theme.green,
            3 => theme.yellow,
            4 => theme.blue,
            5 => theme.magenta,
            6 => theme.cyan,
            7 => theme.foreground.opacity(0.85),
            8 => theme.muted_foreground,
            9 => theme.red_light,
            10 => theme.green_light,
            11 => theme.yellow_light,
            12 => theme.blue_light,
            13 => theme.magenta_light,
            14 => theme.cyan_light,
            _ => theme.foreground,
        },
    }
}
