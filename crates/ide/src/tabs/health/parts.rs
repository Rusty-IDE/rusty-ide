//! What the lists and the selected file have in common.

use gpui_kit::{component::ActiveTheme as _, *};
use rusty_app::analysis::{Band, Severity};

pub use crate::rows::{column, draw_line, draw_names, quiet, wide};

pub fn color_of(band: Band, cx: &App) -> Hsla {
    let theme = cx.theme();
    match band {
        Band::Excellent => theme.success,
        Band::Good => theme.info,
        Band::Fair => theme.warning,
        Band::NeedsWork => theme.primary,
        Band::AtRisk => theme.danger,
    }
}

/// A score with what it means.
pub fn draw_score(score: Option<f64>, cx: &App) -> Div {
    let Some(score) = score else {
        return quiet("not measured", cx);
    };
    let band = Band::of(score);
    let text = format!("{score:.1} · {}", band.label());
    div().text_color(color_of(band, cx)).child(text)
}

/// Shows how bad something is.
pub fn draw_dot(severity: Severity, cx: &App) -> Div {
    let theme = cx.theme();
    let color = match severity {
        Severity::Critical | Severity::High => theme.danger,
        Severity::Medium => theme.warning,
        Severity::Low => theme.muted_foreground,
    };
    div().size_2().flex_none().rounded_full().bg(color)
}
