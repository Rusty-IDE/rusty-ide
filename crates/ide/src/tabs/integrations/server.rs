//! The form for a server of the user.

use gpui_kit::{
    component::{
        button::{Button, ButtonVariants as _},
        checkbox::Checkbox,
        h_flex,
        input::{Input, InputState},
        select::{Select, SelectEvent, SelectState},
        v_flex, ActiveTheme as _, IndexPath,
    },
    *,
};
use rusty_app::models::{OwnServer, SERVER_KINDS};

use crate::shared::{field, Shared};

/// The user described a server. This is its name.
pub struct ServerSaved(pub String);

/// See the module.
pub struct ServerForm {
    shared: Shared,
    /// What the user described so far, without what is in the fields.
    server: OwnServer,
    kinds: Entity<SelectState<Vec<SharedString>>>,
    label: Entity<InputState>,
    address: Entity<InputState>,
    window: Entity<InputState>,
    model: Entity<InputState>,
    problem: Option<String>,
    _follows: Subscription,
}

impl EventEmitter<ServerSaved> for ServerForm {}

impl ServerForm {
    /// Without a known server it is for a new one.
    pub fn new(
        shared: Shared,
        known: Option<OwnServer>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let first = &SERVER_KINDS[0];
        let server = known.unwrap_or_else(|| OwnServer {
            address: first.address.into(),
            speaks: first.speaks,
            ..OwnServer::default()
        });
        let kind = SERVER_KINDS
            .iter()
            .position(|kind| kind.speaks == server.speaks);
        let kinds = SERVER_KINDS.iter().map(|kind| kind.label.into()).collect();
        let kinds = cx.new(|cx| SelectState::new(kinds, kind.map(IndexPath::new), window, cx));
        let mut input = |text: String| cx.new(|cx| InputState::new(window, cx).default_value(text));
        let tokens = server.window.map(|tokens| tokens.to_string());
        Self {
            label: input(server.label.clone()),
            address: input(server.address.clone()),
            window: input(tokens.unwrap_or_default()),
            model: input(server.model.clone()),
            _follows: cx.subscribe_in(&kinds, window, Self::kind_picked),
            shared,
            server,
            kinds,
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
        // A server that exists keeps its address.
        if self.server.name.is_empty() {
            self.address
                .update(cx, |field, cx| field.set_value(kind.address, window, cx));
        }
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        match self.described(cx) {
            Ok(server) => {
                let mut name = String::new();
                let put = |settings: &mut _| name = put_server(settings, server);
                self.shared.change_settings(put, cx);
                cx.emit(ServerSaved(name));
            }
            Err(why) => {
                self.problem = Some(why);
                cx.notify();
            }
        }
    }

    fn described(&self, cx: &App) -> Result<OwnServer, String> {
        let text = |field: &Entity<InputState>| field.read(cx).value().trim().to_owned();
        let window = text(&self.window);
        let window = if window.is_empty() {
            None
        } else {
            let tokens = window.parse().ok().filter(|tokens| *tokens > 0);
            Some(tokens.ok_or("The context window is a number of tokens, such as 32000.")?)
        };
        let server = OwnServer {
            label: text(&self.label),
            address: text(&self.address),
            window,
            model: text(&self.model),
            ..self.server.clone()
        };
        server.check()?;
        Ok(server)
    }
}

fn put_server(settings: &mut rusty_app::settings::Settings, server: OwnServer) -> String {
    settings.put_server(server)
}

impl Render for ServerForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let needs_key = Checkbox::new("needs-key")
            .label("It wants an API key")
            .checked(self.server.needs_key)
            .on_change(cx.listener(|form, needs_key, _, cx| {
                form.server.needs_key = *needs_key;
                cx.notify();
            }));
        let problem = self.problem.clone();
        let problem = problem.map(|why| div().text_sm().text_color(cx.theme().danger).child(why));
        let save = Button::new("save-server")
            .primary()
            .label("Save")
            .on_click(cx.listener(|form, _, _, cx| form.save(cx)));
        v_flex()
            .gap_4()
            .child(field("Kind", "").child(Select::new(&self.kinds)))
            .child(field("Name", "").child(Input::new(&self.label).id("server-label")))
            .child(
                field("Address", "With the version, such as /v1.")
                    .child(Input::new(&self.address).id("server-address")),
            )
            .child(needs_key)
            .child(
                field(
                    "Context window",
                    "How many tokens its models can read. Empty when you do not know.",
                )
                .child(Input::new(&self.window).id("server-window")),
            )
            .child(
                field("Model", "Only for a server that does not list its models.")
                    .child(Input::new(&self.model).id("server-model")),
            )
            .children(problem)
            .child(h_flex().justify_end().child(save))
    }
}
