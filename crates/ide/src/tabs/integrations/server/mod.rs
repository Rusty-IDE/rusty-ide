//! The form for a provider that the user adds, at any address and with any key. `view.rs` draws it, and `headers.rs` is its part
//! for more headers.
//!
//! The key and the values of the headers go to the key store. They are never shown again.

mod headers;
mod view;

use gpui_kit::{
    component::{
        input::InputState,
        select::{SelectEvent, SelectState},
        IndexPath,
    },
    *,
};
use rusty_app::models::{KeyWish, OwnServer, ServerKind, ServerSecrets, SERVER_KINDS};

use crate::shared::Shared;

use self::headers::Headers;

/// How an address looks.
const ADDRESS: &str = "https://api.example.com/v1";

/// The user described a provider. This is its name.
pub struct ServerSaved(pub String);

/// See the module.
pub struct ServerForm {
    shared: Shared,
    /// What the user described so far, without what is in the fields.
    server: OwnServer,
    kinds: Entity<SelectState<Vec<SharedString>>>,
    label: Entity<InputState>,
    address: Entity<InputState>,
    /// Empty when the saved key stays.
    key: Entity<InputState>,
    key_header: Entity<InputState>,
    window: Entity<InputState>,
    model: Entity<InputState>,
    headers: Entity<Headers>,
    /// Whether the seldom needed fields are shown.
    shows_more: bool,
    works: bool,
    /// Whether it had a key when the form was opened.
    had_key: bool,
    problem: Option<String>,
    _follows: Subscription,
}

impl EventEmitter<ServerSaved> for ServerForm {}

impl ServerForm {
    /// Without a known one it is for a new one.
    pub fn new(
        shared: Shared,
        known: Option<OwnServer>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let server = known.unwrap_or_else(|| OwnServer {
            needs_key: SERVER_KINDS[0].needs_key,
            speaks: SERVER_KINDS[0].speaks,
            ..OwnServer::default()
        });
        let kind = ServerKind::place_of(&server).map(IndexPath::new);
        let kinds = SERVER_KINDS.iter().map(|kind| kind.label.into()).collect();
        let kinds = cx.new(|cx| SelectState::new(kinds, kind, window, cx));
        let key_hint = if server.name.is_empty() {
            "Paste it here"
        } else {
            "A new key replaces the saved one"
        };
        let mut input = |text: &str, hint: &'static str| {
            let text = text.to_owned();
            cx.new(|cx| {
                let field = InputState::new(window, cx).placeholder(hint);
                field.default_value(text)
            })
        };
        Self {
            label: input(&server.label, ""),
            address: input(&server.address, ADDRESS),
            key_header: input(&server.key_header, ""),
            window: input(&number(server.window), ""),
            model: input(&server.model, ""),
            key: cx.new(|cx| {
                let field = InputState::new(window, cx).placeholder(key_hint);
                field.masked(true)
            }),
            headers: cx.new(|cx| Headers::new(&server.headers, window, cx)),
            shows_more: server.has_more(),
            had_key: !server.name.is_empty() && server.needs_key,
            _follows: cx.subscribe_in(&kinds, window, Self::kind_picked),
            shared,
            server,
            kinds,
            works: false,
            problem: None,
        }
    }

    /// Fills in what is usual for this kind.
    fn kind_picked(
        &mut self,
        _: &Entity<SelectState<Vec<SharedString>>>,
        event: &SelectEvent<Vec<SharedString>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let SelectEvent::Confirm(Some(label)) = event else {
            return;
        };
        let mut kinds = SERVER_KINDS.iter();
        let Some(kind) = kinds.find(|kind| kind.label == label.as_ref()) else {
            return;
        };
        self.server.speaks = kind.speaks;
        // One that exists keeps the rest.
        if self.server.name.is_empty() {
            self.server.needs_key = kind.needs_key;
            let mut fill = |field: &Entity<InputState>, text: &'static str| {
                field.update(cx, |field, cx| field.set_value(text, window, cx));
            };
            fill(&self.address, kind.address);
            if let Some(name) = kind.name() {
                fill(&self.label, name);
            }
        }
        cx.notify();
    }

    /// The secrets go first, so that it can be asked as soon as it is in the settings.
    fn save(&mut self, cx: &mut Context<Self>) {
        if self.works {
            return;
        }
        let (server, secrets) = match self.described(cx) {
            Ok(described) => described,
            Err(why) => {
                self.problem = Some(why);
                cx.notify();
                return;
            }
        };
        self.works = true;
        self.problem = None;
        let models = self.shared.app.models.clone();
        cx.spawn(async move |form, cx| {
            let kept = models.keep_secrets(&server, secrets).await;
            form.update(cx, |form, cx| {
                form.works = false;
                match kept {
                    Ok(()) => form.put(server, cx),
                    Err(why) => form.problem = Some(why),
                }
                cx.notify();
            })
        })
        .detach_and_log_err(cx);
        cx.notify();
    }

    fn put(&self, server: OwnServer, cx: &mut Context<Self>) {
        let name = server.name.clone();
        let put = |settings: &mut rusty_app::settings::Settings| drop(settings.put_server(server));
        self.shared.change_settings(put, cx);
        cx.emit(ServerSaved(name));
    }

    fn described(&self, cx: &App) -> Result<(OwnServer, ServerSecrets), String> {
        let text = |field: &Entity<InputState>| field.read(cx).value().trim().to_owned();
        let window = text(&self.window);
        let window = if window.is_empty() {
            None
        } else {
            let tokens = window.parse().ok().filter(|tokens| *tokens > 0);
            Some(tokens.ok_or("The context window is a number of tokens, such as 32000.")?)
        };
        let (headers, new_values) = self.headers.read(cx).described(cx)?;
        let mut server = OwnServer {
            label: text(&self.label),
            address: text(&self.address),
            key_header: text(&self.key_header),
            window,
            model: text(&self.model),
            headers,
            ..self.server.clone()
        }
        .tidied();
        server.check()?;
        if server.name.is_empty() {
            server.name = self.shared.settings.read(cx).free_server_name();
        }
        let is_gone = |name: &&String| !server.headers.contains(name);
        let secrets = ServerSecrets {
            key: self.key_wish(text(&self.key)),
            headers: new_values,
            dropped_headers: self
                .server
                .headers
                .iter()
                .filter(is_gone)
                .cloned()
                .collect(),
        };
        Ok((server, secrets))
    }
}

impl ServerForm {
    fn key_wish(&self, entered: String) -> KeyWish {
        match (self.server.needs_key, entered.is_empty()) {
            (true, false) => KeyWish::Replace(entered),
            (false, _) if self.had_key => KeyWish::Forget,
            _ => KeyWish::Keep,
        }
    }
}

/// Empty when it is not known.
fn number(tokens: Option<u64>) -> String {
    tokens.map(|tokens| tokens.to_string()).unwrap_or_default()
}
