//! The MCP servers of the project: which there are, whether they work, and which tools they give the agent.
//!
//! `view.rs` draws the page, `details.rs` the server the user looks at, and `form/` is for adding and changing one.

mod details;
mod form;
mod tab;
mod view;

use std::{future::Future, sync::Arc};

use gpui_kit::{component::WindowExt as _, *};
use rusty_app::{
    mcp::{Answered, McpServer, McpServers},
    projects::Project,
};

use crate::shared::{follow, Shared};

use self::form::{McpForm, McpSaved};

/// See the module.
pub struct McpPage {
    shared: Shared,
    servers: Arc<dyn McpServers>,
    /// What is known about each.
    answers: Entity<Answered>,
    /// The name of the one the user looks at. Without it that is the first one.
    chosen: Option<String>,
    _follows: [Subscription; 2],
}

impl McpPage {
    pub fn new(project: &Project, shared: Shared, cx: &mut Context<Self>) -> Self {
        let servers = project.mcp().clone();
        let answers = follow(servers.answers(), cx);
        servers.ask_new();
        Self {
            _follows: [
                cx.observe(&shared.settings, |_, _, cx| cx.notify()),
                cx.observe(&answers, |_, _, cx| cx.notify()),
            ],
            shared,
            servers,
            answers,
            chosen: None,
        }
    }

    fn chosen(&self) -> Option<McpServer> {
        let mut all = self.servers.all();
        let is_chosen = |server: &McpServer| Some(&server.name) == self.chosen.as_ref();
        let place = all.iter().position(is_chosen).unwrap_or(0);
        (place < all.len()).then(|| all.swap_remove(place))
    }

    /// Opens the form, for a new server when none is known.
    fn describe(&self, known: Option<McpServer>, window: &mut Window, cx: &mut Context<Self>) {
        let title = known.as_ref().map_or("Add an MCP server".into(), |server| {
            format!("Change “{}”", server.name)
        });
        let form = cx.new(|cx| McpForm::new(self.servers.clone(), known, window, cx));
        let saved = cx.subscribe_in(&form, window, |page, _, saved: &McpSaved, window, cx| {
            page.chosen = Some(saved.0.clone());
            window.close_dialog(cx);
            cx.notify();
        });
        // It lives as long as the form.
        saved.detach();
        window.open_dialog(cx, move |dialog, _, _| {
            dialog.title(title.clone()).w(px(520.)).child(form.clone())
        });
    }

    fn want_to_remove(&self, name: String, window: &mut Window, cx: &mut Context<Self>) {
        let page = cx.entity();
        window.open_alert_dialog(cx, move |dialog, _, _| {
            let (page, name) = (page.clone(), name.clone());
            dialog
                .confirm()
                .title(format!("Remove “{name}”?"))
                .description("Its tokens and other secrets are removed, too.")
                .ok_text("Remove")
                .on_ok(move |_, _, cx| {
                    page.update(cx, |page, cx| {
                        let (servers, name) = (page.servers.clone(), name.clone());
                        page.tell_problems(async move { servers.remove(name).await }, cx);
                    });
                    true
                })
        });
    }

    /// The page follows by itself when it works.
    fn tell_problems(
        &self,
        work: impl Future<Output = Result<(), String>> + 'static,
        cx: &mut Context<Self>,
    ) {
        let shared = self.shared.clone();
        cx.spawn(async move |_, cx| {
            if let Err(why) = work.await {
                cx.update(|cx| shared.tell(why, cx));
            }
        })
        .detach();
    }
}
