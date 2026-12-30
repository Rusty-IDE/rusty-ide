//! Draws how full the conversation is.

use gpui_kit::{
    component::{h_flex, progress::Progress, tooltip::Tooltip, ActiveTheme as _},
    TestSupportExt as _, *,
};
use rusty_app::runs::words::tokens;

use super::Chat;

/// From how many percent on the user is told with a colour. The core shortens the older part at 80.
const ALMOST_FULL: u64 = 70;
const FULL: u64 = 80;

impl Chat {
    /// A small bar. The numbers are shown when the mouse is over it.
    pub(super) fn draw_fill(&self, cx: &App) -> Option<impl IntoElement> {
        let fill = self.conversation.fill()?;
        let (theme, percent) = (cx.theme(), fill.percent());
        let color = match percent {
            FULL.. => theme.danger,
            ALMOST_FULL.. => theme.warning,
            _ => theme.primary,
        };
        let about = format!(
            "The conversation has {} of {} tokens, {} are left. When it is {FULL}% full, its older part is shortened",
            tokens(fill.used),
            tokens(fill.window),
            tokens(fill.left()),
        );
        let bar = Progress::new("fill-bar")
            .value(percent as f32)
            .color(color)
            .accessibility_label("Context");
        let meter = h_flex()
            .id("fill")
            .test_support()
            .aria_label(format!("Context {percent}% full"))
            .flex_none()
            .gap_2()
            .text_xs()
            .text_color(theme.muted_foreground)
            .child(div().w(rems(4.)).child(bar))
            .child(format!("{percent}%"))
            .tooltip(move |window, cx| Tooltip::new(about.clone()).build(window, cx));
        Some(meter)
    }
}
