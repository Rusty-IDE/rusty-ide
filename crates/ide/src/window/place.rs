//! Where the window is on the screen.

use std::{sync::Arc, time::Duration};

use gpui_kit::*;
use rusty_app::{
    memory::{Memory, WindowPlace},
    saved::Saved,
};

/// While the user drags the window it moves all the time, and only the end is saved.
const UNTIL_IT_RESTS: Duration = Duration::from_millis(500);

/// Where it was the last time. `None` when that place is on no screen any more.
pub fn last(memory: &Memory, cx: &App) -> Option<WindowBounds> {
    let place = memory.window?;
    let place = Bounds {
        origin: point(px(place.x), px(place.y)),
        size: size(px(place.width), px(place.height)),
    };
    let mut screens = cx.displays().into_iter();
    let is_visible = screens.any(|screen| screen.bounds().intersects(&place));
    is_visible.then_some(WindowBounds::Windowed(place))
}

/// Saves where it is now, unless the task is dropped before.
pub fn remember<T>(memory: Arc<dyn Saved<Memory>>, window: &Window, cx: &Context<T>) -> Task<()> {
    let place = window.window_bounds().get_bounds();
    let place = WindowPlace {
        x: place.origin.x.into(),
        y: place.origin.y.into(),
        width: place.size.width.into(),
        height: place.size.height.into(),
    };
    cx.background_spawn({
        let rests = cx.background_executor().timer(UNTIL_IT_RESTS);
        async move {
            rests.await;
            // Nobody misses it when it cannot be saved.
            drop(memory.change(Box::new(|memory| memory.window = Some(place))));
        }
    })
}
