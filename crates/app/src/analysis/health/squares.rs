//! Fills a space with rectangles that are as large as their weight, and as square as possible.

/// A rectangle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// Each thing comes with its weight, which is more than 0. The answer has the largest first.
///
/// They are put into rows along the shorter side of what is left. A row takes one more as long as that makes its rectangles more
/// square.
pub fn squares<T>(mut things: Vec<(T, f64)>, mut room: Place) -> Vec<(T, Place)> {
    things.sort_by(|(_, one), (_, other)| other.total_cmp(one));
    let weight: f64 = things.iter().map(|(_, weight)| weight).sum();
    if weight <= 0. || room.width <= 0. || room.height <= 0. {
        return Vec::new();
    }
    let area = room.width * room.height / weight;
    let areas: Vec<_> = things.iter().map(|(_, weight)| weight * area).collect();
    let mut places = Vec::with_capacity(areas.len());
    while places.len() < areas.len() {
        let rest = &areas[places.len()..];
        let side = room.width.min(room.height);
        let mut row = 1;
        while row < rest.len() && stretch(&rest[..=row], side) <= stretch(&rest[..row], side) {
            row += 1;
        }
        places.extend(fill_row(&rest[..row], &mut room));
    }
    let things = things.into_iter().map(|(thing, _)| thing);
    things.zip(places).collect()
}

/// How far the worst one is from a square, in a row that is as long as the side. 1 is a square.
fn stretch(row: &[f64], side: f64) -> f64 {
    let sum: f64 = row.iter().sum();
    let worst = |area: &f64| {
        let ratio = side * side * area / (sum * sum);
        ratio.max(1. / ratio)
    };
    row.iter().map(worst).fold(0., f64::max)
}

/// Takes the space of the row away from the `room`.
fn fill_row(row: &[f64], room: &mut Place) -> Vec<Place> {
    let sum: f64 = row.iter().sum();
    let is_wide = room.width >= room.height;
    let thick = sum / if is_wide { room.height } else { room.width };
    let mut start = 0.;
    let places = row.iter().map(|area| {
        let long = area / thick;
        let place = if is_wide {
            Place {
                x: room.x,
                y: room.y + start,
                width: thick,
                height: long,
            }
        } else {
            Place {
                x: room.x + start,
                y: room.y,
                width: long,
                height: thick,
            }
        };
        start += long;
        place
    });
    let places = places.collect();
    if is_wide {
        room.x += thick;
        room.width -= thick;
    } else {
        room.y += thick;
        room.height -= thick;
    }
    places
}
