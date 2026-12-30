//! Draws all files at once: as large as their code, in the color of their health.

use gpui_kit::{
    component::{
        button::Button, h_flex, tooltip::Tooltip, v_flex, ActiveTheme as _, ElementExt as _,
        IconName, Sizable as _,
    },
    TestSupportExt as _, *,
};
use rusty_app::analysis::{map, AnalysedFile, Health, Place, Tile, What};

use super::{parts::color_of, HealthTab};

/// A file that is smaller has no space for its name.
const SMALLEST_NAMED: (f64, f64) = (64., 20.);

impl HealthTab {
    pub(super) fn draw_map(&self, health: &Health, cx: &mut Context<Self>) -> Div {
        let files = health.files(&self.filter);
        let (width, height) = (self.map_size.width, self.map_size.height);
        let tiles = map(&files, &self.map_folder, width.to_f64(), height.to_f64());
        let tiles = tiles.iter().map(|tile| self.draw_tile(tile, cx));
        let tiles: Vec<_> = tiles.collect();
        let tab = cx.entity();
        let space = div()
            .on_prepaint(move |bounds, window, cx| {
                if tab.read(cx).map_size == bounds.size {
                    return;
                }
                tab.update(cx, |tab, _| tab.map_size = bounds.size);
                // Nothing can be drawn again while it is drawn.
                let tab = tab.clone();
                window.on_next_frame(move |_, cx| tab.update(cx, |_, cx| cx.notify()));
            })
            .relative()
            .size_full()
            .overflow_hidden()
            .children(tiles);
        let about = "Larger files have more code. A click on a folder goes into it.";
        let filter = self.draw_filter(about.into(), cx);
        v_flex()
            .size_full()
            .child(filter.children(self.draw_way_out(cx)))
            .child(div().flex_1().min_h_0().px_3().pb_3().child(space))
    }

    /// Leads from the folder that fills the map to the one around it.
    fn draw_way_out(&self, cx: &mut Context<Self>) -> Option<Button> {
        let folder = &self.map_folder;
        if folder.is_empty() {
            return None;
        }
        let around = folder.rsplit_once('/').map_or("", |(around, _)| around);
        let around = around.to_owned();
        let button = Button::new("map-out")
            .outline()
            .xsmall()
            .icon(IconName::ArrowUp)
            .label(folder.clone())
            .tooltip("Go to the folder around it")
            .on_click(cx.listener(move |tab, _, _, cx| tab.fill_map(around.clone(), cx)));
        Some(button)
    }

    fn fill_map(&mut self, folder: String, cx: &mut Context<Self>) {
        self.map_folder = folder;
        cx.notify();
    }

    fn draw_tile(&self, tile: &Tile<'_>, cx: &Context<Self>) -> AnyElement {
        match &tile.what {
            What::Folder { path, name } => {
                draw_folder(tile.place, path, name.clone(), cx).into_any_element()
            }
            What::File(file) => self.draw_square(tile.place, file, cx).into_any_element(),
        }
    }

    fn draw_square(
        &self,
        place: Place,
        file: &AnalysedFile,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let is_selected = self.selected.as_deref() == Some(&*file.path);
        let color = file.band().map_or(theme.muted, |band| color_of(band, cx));
        let is_named = place.width >= SMALLEST_NAMED.0 && place.height >= SMALLEST_NAMED.1;
        let name = is_named.then(|| file.path.rsplit('/').next().unwrap_or_default().to_owned());
        let health = file
            .health()
            .map_or("not measured".into(), |health| format!("{health:.1}"));
        let about = format!("{}: {health}, {} lines", file.path, file.lines());
        let path = file.path.clone();
        put(place)
            .id(SharedString::from(format!("map {path}")))
            .test_support()
            .role(Role::Button)
            .aria_label(SharedString::from(path.clone()))
            .cursor_pointer()
            .border_1()
            .border_color(if is_selected {
                theme.foreground
            } else {
                theme.background
            })
            .bg(color.opacity(if is_selected { 0.9 } else { 0.55 }))
            .hover(move |square| square.bg(color.opacity(0.8)))
            .px_1()
            .text_xs()
            .children(name.map(|name| div().truncate().child(name)))
            .tooltip(move |window, cx| Tooltip::new(about.clone()).build(window, cx))
            .on_click(cx.listener(move |tab, _, _, cx| {
                // Those around it hear the click, too.
                cx.stop_propagation();
                tab.select(Some(path.clone()), cx);
            }))
    }
}

fn draw_folder(
    place: Place,
    path: &str,
    name: Option<String>,
    cx: &Context<HealthTab>,
) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let (hover, about) = (theme.accent, SharedString::from(path.to_owned()));
    let folder = path.to_owned();
    put(place)
        .id(SharedString::from(format!("map-folder {path}")))
        .test_support()
        .role(Role::Button)
        .aria_label(about.clone())
        .cursor_pointer()
        .border_1()
        .border_color(theme.border)
        .bg(theme.sidebar)
        .hover(move |frame| frame.bg(hover))
        .px_1()
        .text_xs()
        .text_color(theme.muted_foreground)
        .children(name.map(|name| h_flex().child(div().truncate().child(name))))
        .tooltip(move |window, cx| Tooltip::new(about.clone()).build(window, cx))
        .on_click(cx.listener(move |tab, _, _, cx| {
            cx.stop_propagation();
            tab.fill_map(folder.clone(), cx);
        }))
}

fn put(place: Place) -> Div {
    let pixels = |size: f64| px(size as f32);
    div()
        .absolute()
        .left(pixels(place.x))
        .top(pixels(place.y))
        .w(pixels(place.width))
        .h(pixels(place.height))
        .overflow_hidden()
}
