//! What the MCP servers are as a tab.

use gpui_kit::{component::Icon, *};

use crate::{mountable::Mountable, tabs::Tab, theme};

use super::McpPage;

impl Mountable for McpPage {
    fn title(&self, _: &App) -> SharedString {
        "MCP servers".into()
    }

    fn icon(&self) -> Icon {
        theme::mcp_icon()
    }
}

impl Tab for McpPage {}
