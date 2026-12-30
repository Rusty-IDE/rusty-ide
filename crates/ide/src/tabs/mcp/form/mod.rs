//! The form for a server. It asks what one of the [`FORMS`] asks, so it does not know any server itself. `view.rs` draws it.
//!
//! What is secret goes to the key store and is never shown again. To change a server, the user enters it once more.

mod view;

use std::sync::Arc;

use gpui_kit::{
    component::{
        input::InputState,
        select::{SelectEvent, SelectState},
        IndexPath,
    },
    *,
};
use rusty_app::mcp::{Draft, Filled, Form, McpServer, McpServers, QuestionKind, FORMS};

use crate::secret_lines::SecretLines;

type Forms = SelectState<Vec<SharedString>>;

/// The user described a server. This is its name.
pub struct McpSaved(pub String);

/// See the module.
pub struct McpForm {
    servers: Arc<dyn McpServers>,
    /// The one that is changed. It keeps its name and its form.
    known: Option<McpServer>,
    form: &'static Form,
    forms: Entity<Forms>,
    name: Entity<InputState>,
    /// A field for each question of the form.
    answers: Vec<Entity<InputState>>,
    /// The variables or headers that the user adds.
    lines: Entity<SecretLines>,
    works: bool,
    problem: Option<String>,
    _follows: Subscription,
}

impl EventEmitter<McpSaved> for McpForm {}

impl McpForm {
    /// Without a known one it is for a new one.
    pub fn new(
        servers: Arc<dyn McpServers>,
        known: Option<McpServer>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let form = known.as_ref().map_or(FORMS[0], Form::of);
        let labels = FORMS.iter().map(|form| form.label.into()).collect();
        let first = Some(IndexPath::new(0));
        let forms = cx.new(|cx| SelectState::new(labels, first, window, cx));
        let name = known.as_ref().map_or(form.usual_name, |known| &known.name);
        let name = name.to_owned();
        Self {
            _follows: cx.subscribe_in(&forms, window, Self::form_picked),
            answers: fields(form, known.as_ref(), window, cx),
            lines: lines(form, known.as_ref(), window, cx),
            name: cx.new(|cx| InputState::new(window, cx).default_value(name)),
            servers,
            known,
            form,
            forms,
            works: false,
            problem: None,
        }
    }

    fn form_picked(
        &mut self,
        _: &Entity<Forms>,
        event: &SelectEvent<Vec<SharedString>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let SelectEvent::Confirm(Some(label)) = event else {
            return;
        };
        let mut forms = FORMS.iter();
        let Some(form) = forms.find(|form| form.label == label.as_ref()) else {
            return;
        };
        self.form = form;
        self.answers = fields(form, None, window, cx);
        self.lines = lines(form, None, window, cx);
        self.problem = None;
        self.name.update(cx, |name, cx| {
            name.set_value(form.usual_name, window, cx);
        });
        cx.notify();
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        if self.works {
            return;
        }
        let filled = match self.filled(cx) {
            Ok(filled) => filled,
            Err(why) => {
                self.problem = Some(why);
                cx.notify();
                return;
            }
        };
        self.works = true;
        self.problem = None;
        let servers = self.servers.clone();
        cx.spawn(async move |form, cx| {
            let name = filled.server.name.clone();
            let saved = servers.put(filled).await;
            form.update(cx, |form, cx| {
                form.works = false;
                match saved {
                    Ok(()) => cx.emit(McpSaved(name)),
                    Err(why) => form.problem = Some(why),
                }
                cx.notify();
            })
        })
        .detach_and_log_err(cx);
        cx.notify();
    }

    fn filled(&self, cx: &App) -> Result<Filled, String> {
        let text = |field: &Entity<InputState>| field.read(cx).value().trim().to_owned();
        let name = text(&self.name);
        let is_there = self.servers.all().iter().any(|server| server.name == name);
        if self.known.is_none() && is_there {
            return Err(format!("There is already a server “{name}”."));
        }
        let (added, values) = self.lines.read(cx).described(cx)?;
        let questions = self.form.questions.iter().zip(&self.answers);
        let mut filled = self.form.fill(Draft {
            name,
            answers: questions
                .map(|(question, field)| (question.name.into(), text(field)))
                .collect(),
            added,
            values,
        })?;
        filled.server.is_on = self.known.as_ref().is_none_or(|known| known.is_on);
        Ok(filled)
    }
}

/// A field for each question, with what is known.
fn fields(
    form: &Form,
    known: Option<&McpServer>,
    window: &mut Window,
    cx: &mut Context<McpForm>,
) -> Vec<Entity<InputState>> {
    let questions = form.questions.iter();
    let fields = questions.map(|question| {
        let answer = known.and_then(|known| known.answers.get(question.name));
        let answer = answer.cloned().unwrap_or_default();
        let is_secret = question.kind == QuestionKind::Secret;
        let hint = match known {
            Some(_) if is_secret => "Enter it again",
            _ => "",
        };
        cx.new(|cx| {
            let field = InputState::new(window, cx).placeholder(hint);
            field.default_value(answer).masked(is_secret)
        })
    });
    fields.collect()
}

fn lines(
    form: &Form,
    known: Option<&McpServer>,
    window: &mut Window,
    cx: &mut Context<McpForm>,
) -> Entity<SecretLines> {
    let what = form.adds.unwrap_or_default();
    let known = known.filter(|_| form.adds.is_some());
    let names = known.map_or(&[][..], |known| &known.secrets);
    cx.new(|cx| SecretLines::new(what, names, window, cx))
}
