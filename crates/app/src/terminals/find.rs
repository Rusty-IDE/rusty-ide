//! Searches in what was printed.

use alacritty_terminal::{
    grid::Dimensions,
    index::{Boundary, Direction, Point, Side},
    selection::{Selection, SelectionType},
    term::search::RegexSearch,
};

use super::Terminal;

/// Where to search, as seen from what is selected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Where {
    /// Everything, from the end.
    FromEnd,
    Above,
    Below,
}

impl Terminal {
    /// Selects the next place with this text and shows it. It begins again at the other end. `false` when there is none.
    ///
    /// Small letters in the text also find big ones.
    pub fn find(&self, text: &str, place: Where) -> bool {
        // An empty text would be found everywhere.
        let search = (!text.is_empty()).then(|| RegexSearch::new(&as_it_is(text)));
        let mut term = self.term.lock();
        let selected = term.selection.take().and_then(|it| it.to_range(&*term));
        let Some(Ok(mut search)) = search else {
            return false;
        };
        let end = Point::new(term.bottommost_line(), term.last_column());
        let (from, direction, side) = match (place, selected) {
            (Where::Above, Some(selected)) => {
                let before = selected.start.sub(&*term, Boundary::None, 1);
                (before, Direction::Left, Side::Right)
            }
            (Where::Below, Some(selected)) => {
                let behind = selected.end.add(&*term, Boundary::None, 1);
                (behind, Direction::Right, Side::Left)
            }
            _ => (end, Direction::Left, Side::Right),
        };
        let from = from.grid_clamp(&*term, Boundary::Grid);
        let Some(found) = term.search_next(&mut search, from, direction, side, None) else {
            return false;
        };
        let mut selection = Selection::new(SelectionType::Simple, *found.start(), Side::Left);
        selection.update(*found.end(), Side::Right);
        term.selection = Some(selection);
        term.scroll_to_point(*found.start());
        true
    }
}

/// The library searches for patterns. This is one that finds only the text.
fn as_it_is(text: &str) -> String {
    let letters = text.chars().flat_map(|letter| {
        let escape = letter.is_ascii_punctuation().then_some('\\');
        escape.into_iter().chain([letter])
    });
    letters.collect()
}
