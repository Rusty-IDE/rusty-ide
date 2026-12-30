//! The colours and pictures. The colours are those of the first Rusty. They are in `assets/theme.json`, a dark and a light set.

use std::sync::{Arc, LazyLock};

use gpui_kit::{
    component::{Icon, Theme, ThemeMode, ThemeRegistry},
    *,
};
use rusty_app::settings::{self, Appearance};

const COLOURS: &str = include_str!("../assets/theme.json");

static LOGO_ON_DARK: LazyLock<Arc<Image>> =
    LazyLock::new(|| png(include_bytes!("../assets/logo-dark.png")));
static LOGO_ON_LIGHT: LazyLock<Arc<Image>> =
    LazyLock::new(|| png(include_bytes!("../assets/logo-light.png")));

fn png(bytes: &[u8]) -> Arc<Image> {
    Arc::new(Image::from_bytes(ImageFormat::Png, bytes.into()))
}

/// Makes our colours the ones to use.
pub fn load(cx: &mut App) -> anyhow::Result<()> {
    ThemeRegistry::global_mut(cx).load_themes_from_str(COLOURS)?;
    let ours = ThemeRegistry::global(cx).themes();
    let (dark, light) = (ours.get("Rusty Dark"), ours.get("Rusty Light"));
    if let (Some(dark), Some(light)) = (dark.cloned(), light.cloned()) {
        let theme = Theme::global_mut(cx);
        theme.dark_theme = dark;
        theme.light_theme = light;
    }
    Ok(())
}

/// Looks the way the user wants it.
pub fn apply(wanted: &Appearance, window: &Window, cx: &mut App) {
    let mode = match wanted.theme {
        settings::Theme::System => window.appearance().into(),
        settings::Theme::Dark => ThemeMode::Dark,
        settings::Theme::Light => ThemeMode::Light,
    };
    let sizes = Appearance::TEXT_SIZES;
    let text = wanted.text_size.clamp(*sizes.start(), *sizes.end()) as f32;
    Theme::change(mode, None, cx);
    Theme::update(cx, |theme| {
        theme.font_size = px(text);
        theme.mono_font_size = px(text - 2.);
    });
}

/// Our logo, in the colours that can be seen now.
pub fn logo(cx: &App) -> Img {
    let is_dark = Theme::global(cx).is_dark();
    let logo = if is_dark {
        &LOGO_ON_DARK
    } else {
        &LOGO_ON_LIGHT
    };
    img(Arc::clone(logo))
}

/// Several files. GPUI Kit has this one of [Lucide](https://lucide.dev), but not in the app.
pub fn files_icon() -> Icon {
    Icon::default().data(include_bytes!("../assets/files.svg"))
}

/// What small and special models do, also of Lucide.
pub fn intelligence_icon() -> Icon {
    Icon::default().data(include_bytes!("../assets/brain.svg"))
}

/// A new file, also of Lucide.
pub fn new_file_icon() -> Icon {
    Icon::default().data(include_bytes!("../assets/file-plus.svg"))
}

/// A new folder, also of Lucide.
pub fn new_folder_icon() -> Icon {
    Icon::default().data(include_bytes!("../assets/folder-plus.svg"))
}

/// A terminal, also of Lucide.
pub fn terminal_icon() -> Icon {
    Icon::default().data(include_bytes!("../assets/square-terminal.svg"))
}

/// A branch of Git, also of Lucide.
pub fn git_icon() -> Icon {
    Icon::default().data(include_bytes!("../assets/git-branch.svg"))
}

/// To put branches together, also of Lucide.
pub fn merge_icon() -> Icon {
    Icon::default().data(include_bytes!("../assets/git-merge.svg"))
}

/// To put commits on top of others, also of Lucide.
pub fn rebase_icon() -> Icon {
    Icon::default().data(include_bytes!("../assets/layers.svg"))
}

/// A commit of Git, also of Lucide.
pub fn commit_icon() -> Icon {
    Icon::default().data(include_bytes!("../assets/git-commit-horizontal.svg"))
}

/// What does not fit together, also of Lucide.
pub fn conflict_icon() -> Icon {
    Icon::default().data(include_bytes!("../assets/git-merge-conflict.svg"))
}

/// To look what is new on the other side of Git, or of Rusty itself, also of Lucide.
pub fn fetch_icon() -> Icon {
    Icon::default().data(include_bytes!("../assets/cloud-download.svg"))
}

/// To take something out, also of Lucide.
pub fn minus_icon() -> Icon {
    Icon::default().data(include_bytes!("../assets/minus.svg"))
}

/// To undo something, also of Lucide.
pub fn undo_icon() -> Icon {
    Icon::default().data(include_bytes!("../assets/undo-2.svg"))
}

/// To delete something, also of Lucide.
pub fn trash_icon() -> Icon {
    Icon::default().data(include_bytes!("../assets/trash.svg"))
}

/// Skills, also of Lucide.
pub fn skills_icon() -> Icon {
    Icon::default().data(include_bytes!("../assets/wand-sparkles.svg"))
}

/// Workflows, also of Lucide.
pub fn workflows_icon() -> Icon {
    Icon::default().data(include_bytes!("../assets/list-checks.svg"))
}

/// A goal, also of Lucide.
pub fn goal_icon() -> Icon {
    Icon::default().data(include_bytes!("../assets/target.svg"))
}

/// Specs, also of Lucide.
pub fn specs_icon() -> Icon {
    Icon::default().data(include_bytes!("../assets/scroll-text.svg"))
}

/// How good the code is, also of Lucide.
pub fn health_icon() -> Icon {
    Icon::default().data(include_bytes!("../assets/heart-pulse.svg"))
}

/// What the agent did, also of Lucide.
pub fn runs_icon() -> Icon {
    Icon::default().data(include_bytes!("../assets/chart-no-axes-gantt.svg"))
}

/// Upper and lower case, also of Lucide.
pub fn case_icon() -> Icon {
    Icon::default().data(include_bytes!("../assets/case-sensitive.svg"))
}

/// Whole words, also of Lucide.
pub fn word_icon() -> Icon {
    Icon::default().data(include_bytes!("../assets/whole-word.svg"))
}

/// A pattern to search for, also of Lucide.
pub fn pattern_icon() -> Icon {
    Icon::default().data(include_bytes!("../assets/regex.svg"))
}

/// MCP servers, also of Lucide.
pub fn mcp_icon() -> Icon {
    Icon::default().data(include_bytes!("../assets/plug.svg"))
}

/// The integrations, also of Lucide.
pub fn integrations_icon() -> Icon {
    Icon::default().data(include_bytes!("../assets/cpu.svg"))
}
