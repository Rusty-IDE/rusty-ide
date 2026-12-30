//! Everything the user can choose. A new option is a field with a default here, and a line on the settings page.

use serde::{Deserialize, Serialize};

use crate::{
    intelligence::Intelligence,
    mcp::ByProject,
    models::{OwnServer, PickedModel},
};

/// The options, a section for each feature. The names are also those in the file `settings.json`, so changing one loses what
/// the user chose there.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// How the app looks.
    pub appearance: Appearance,
    /// What happens when it starts.
    pub startup: AtStartup,
    /// The model that answers in a new chat. `None` until the user picks one.
    pub model: Option<PickedModel>,
    /// What small and special models do beside it.
    pub intelligence: Intelligence,
    /// Whether Rusty answers the agent in place of the user, see `chats/auto_mode.rs`.
    pub auto_mode: bool,
    /// How providers are reached.
    pub providers: Providers,
    /// What the user hears about while they do something else.
    pub notifications: NotifyAbout,
    /// How terminals work.
    pub terminal: Terminal,
    /// The MCP servers of each project.
    pub mcp_servers: ByProject,
}

/// How the app looks.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Appearance {
    /// The colours.
    pub theme: Theme,
    /// How large text is, in pixels. Everything else grows with it.
    pub text_size: f64,
}

impl Appearance {
    /// The sizes in which the app is usable.
    pub const TEXT_SIZES: std::ops::RangeInclusive<f64> = 11.0..=20.0;
}

impl Default for Appearance {
    fn default() -> Self {
        Self {
            theme: Theme::default(),
            text_size: 14.,
        }
    }
}

/// The colours.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    /// Dark or light, as the system is set.
    #[default]
    System,
    Dark,
    Light,
}

/// What happens when the app starts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AtStartup {
    /// Whether the last project is opened again.
    pub open_last_project: bool,
    /// Whether it looks for a newer version, now and once a day.
    pub look_for_updates: bool,
}

impl Default for AtStartup {
    fn default() -> Self {
        Self {
            open_last_project: true,
            look_for_updates: true,
        }
    }
}

/// What the user hears about in a notification.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct NotifyAbout {
    /// Only while the user looks at another app.
    pub only_in_background: bool,
    /// The agent needs a permission.
    pub permissions: bool,
    /// The agent has a question.
    pub questions: bool,
    /// The agent finished or stopped, or goes on after a limit.
    pub runs: bool,
}

impl Default for NotifyAbout {
    fn default() -> Self {
        Self {
            only_in_background: true,
            permissions: true,
            questions: true,
            runs: true,
        }
    }
}

/// How terminals work.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Terminal {
    /// Whether the option key is `alt` for programs. Otherwise it types the other letters of the keyboard.
    pub option_is_alt: bool,
}

impl Default for Terminal {
    fn default() -> Self {
        Self {
            option_is_alt: true,
        }
    }
}

/// How providers are reached.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Providers {
    /// The address of a company's own GitHub, such as `mine.ghe.com`, for Copilot. Empty for `github.com`. It is used from the
    /// next start on.
    pub company_github: String,
    /// The servers of the user.
    pub own_servers: Vec<OwnServer>,
}
