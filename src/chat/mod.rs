//! One conversation with the agent.
//!
//! # What it does
//! `transcript` says what a chat shows. This file lets the user write, and listens to the run. `items.rs` draws the list,
//! `composer.rs` the text field, and `requests.rs` what the agent asks.
//!
//! # State it owns
//! What is shown, the text the user is writing, and the requests that wait for an answer. The chat itself is saved by the
//! core.
//!
//! # Known weaknesses
//! - When a [`Chat`] is dropped, its run stops, because nobody could answer it. The window therefore keeps every chat it
//!   opened.

mod composer;
mod items;
mod requests;
mod transcript;

use std::collections::{HashMap, HashSet};

use gpui_kit::{
    component::{
        input::{InputEvent, TextareaState},
        message_scroller::MessageScrollerState,
        text::TextViewState,
        v_flex, ActiveTheme as _,
    },
    *,
};
use rusty_core::protocol::{ConversationId, RunEvent, SavedEvent, Update};
use tokio::sync::mpsc::{channel, Receiver, Sender};

use crate::{
    agent::{Asked, Heard, Project, Provider, Request, Work},
    settings::Settings,
};

use self::transcript::{Change, Item, Transcript};

/// How much a run may tell before it waits for the window.
const WAITING_UPDATES: usize = 256;

/// See the module.
pub struct Chat {
    id: ConversationId,
    project: Project,
    settings: Entity<Settings>,
    transcript: Transcript,
    /// The parsed Markdown of answers, by their place in the transcript.
    answers: HashMap<usize, Entity<TextViewState>>,
    /// The tools whose output the user opened, by their place.
    opened: HashSet<usize>,
    list: Entity<MessageScrollerState>,
    text: Entity<TextareaState>,
    requests: Vec<Request>,
    is_working: bool,
    /// Where the runs of this chat tell what happens.
    tell: Sender<Heard>,
    _listens: Task<()>,
    _subscriptions: Vec<Subscription>,
}

/// What the window has to do.
pub enum ChatEvent {
    /// The list of chats is no longer right.
    ListChanged,
    /// The user wants to pick a model.
    PickModel,
}

impl EventEmitter<ChatEvent> for Chat {}

impl Chat {
    /// A chat, which is empty until [`Chat::load`].
    pub fn new(
        id: ConversationId,
        project: Project,
        settings: Entity<Settings>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let text = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(2, 12)
                .submit_on_enter(true)
                .placeholder("What should the agent do?")
        });
        text.update(cx, |text, cx| text.focus(window, cx));
        let list = cx.new(|cx| MessageScrollerState::new(0, cx));
        let subscriptions = vec![
            cx.subscribe_in(&text, window, |chat, _, event, window, cx| {
                if matches!(event, InputEvent::PressEnter { shift: false, .. }) {
                    chat.send(window, cx);
                }
            }),
            cx.observe(&list, |_, _, cx| cx.notify()),
            cx.observe(&settings, |_, _, cx| cx.notify()),
        ];
        let (tell, heard) = channel(WAITING_UPDATES);
        Self {
            id,
            project,
            settings,
            transcript: Transcript::default(),
            answers: HashMap::new(),
            opened: HashSet::new(),
            list,
            text,
            requests: Vec::new(),
            is_working: false,
            tell,
            _listens: Self::listen(heard, window, cx),
            _subscriptions: subscriptions,
        }
    }

    /// Whether the agent works in it.
    pub fn is_working(&self) -> bool {
        self.is_working
    }

    /// Whether the agent waits for the user.
    pub fn needs_answer(&self) -> bool {
        !self.requests.is_empty()
    }

    /// Shows what was saved of the chat.
    pub fn load(&self, cx: &mut Context<Self>) {
        let saved = self.project.chat(self.id);
        cx.spawn(async move |chat, cx| {
            let saved = saved.await;
            chat.update(cx, |chat, cx| {
                match saved {
                    Ok(saved) => chat.transcript = Transcript::saved(&saved.entries),
                    Err(why) => drop(chat.transcript.add(Item::Problem(why))),
                }
                chat.show_all(cx);
            })
        })
        .detach_and_log_err(cx);
    }

    /// Sends what the user wrote: as the answer when the agent asks a question, and as a message otherwise.
    fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.text.read(cx).value().trim().to_owned();
        if text.is_empty() {
            return;
        }
        if let Some(question) = self.open_question() {
            self.requests.remove(question).say(text.clone());
        } else if let Err(why) = self.say(&text, cx) {
            self.add(Item::Problem(why), cx);
            return;
        }
        self.text
            .update(cx, |field, cx| field.set_value("", window, cx));
        self.add(Item::User(text), cx);
        self.list.update(cx, |list, cx| list.scroll_to_end(cx));
    }

    fn open_question(&self) -> Option<usize> {
        let mut requests = self.requests.iter();
        requests.position(|request| matches!(request.asked, Asked::Question(_)))
    }

    /// Gives a message to the agent.
    fn say(&mut self, text: &str, cx: &mut Context<Self>) -> Result<(), String> {
        let model = self.settings.read(cx).model.clone();
        let model = model.ok_or("Pick a model first.")?;
        let provider = Provider::named(&model.provider);
        let provider = provider.ok_or("This version does not know the provider of your model.")?;
        let work = Work {
            chat: self.id,
            text: text.into(),
            provider,
            model: model.name,
        };
        self.project.say(work, self.tell.clone());
        self.is_working = true;
        Ok(())
    }

    fn listen(mut heard: Receiver<Heard>, window: &mut Window, cx: &mut Context<Self>) -> Task<()> {
        cx.spawn_in(window, async move |chat, cx| {
            while let Some(first) = heard.recv().await {
                let told = chat.update_in(cx, |chat, window, cx| {
                    chat.hear(first, window, cx);
                    // Everything that waits is shown at once, so a fast model does not draw the window for every word.
                    while let Ok(more) = heard.try_recv() {
                        chat.hear(more, window, cx);
                    }
                    chat.requests.retain(Request::is_open);
                    cx.notify();
                });
                if told.is_err() {
                    return;
                }
            }
        })
    }

    fn hear(&mut self, heard: Heard, window: &mut Window, cx: &mut Context<Self>) {
        match heard {
            Heard::Update(update) => {
                self.take_back(&update, window, cx);
                let changes = self.transcript.hear(&update);
                self.show(changes, cx);
                if matches!(&update, Update::Saved(saved) if matches!(saved.event, RunEvent::LetIn(_)))
                {
                    cx.emit(ChatEvent::ListChanged);
                }
            }
            Heard::Asked(request) => self.requests.push(request),
            Heard::NotStarted(why) => {
                self.is_working = false;
                self.add(Item::Problem(why), cx);
            }
            Heard::Over(outcome, entries) => {
                self.is_working = false;
                let changes = self.transcript.over(&outcome, &entries);
                self.show(changes, cx);
                cx.emit(ChatEvent::ListChanged);
            }
        }
    }

    /// Puts messages back into the text field that the run did not read before it ended.
    fn take_back(&mut self, update: &Update, window: &mut Window, cx: &mut Context<Self>) {
        let Update::Saved(SavedEvent {
            event: RunEvent::MessagesReturned(messages),
            ..
        }) = update
        else {
            return;
        };
        let texts = messages.iter().map(|(_, message)| message.text());
        let written = self.text.read(cx).value().to_string();
        let texts: Vec<_> = texts
            .chain((!written.is_empty()).then_some(written))
            .collect();
        self.text.update(cx, |field, cx| {
            field.set_value(texts.join("\n\n"), window, cx);
        });
        let note = "The run ended before it read your last message. It is back in the text field.";
        self.add(Item::Note(note.into()), cx);
    }

    fn add(&mut self, item: Item, cx: &mut Context<Self>) {
        let change = self.transcript.add(item);
        self.show(vec![change], cx);
    }

    /// Draws the whole chat again.
    fn show_all(&mut self, cx: &mut Context<Self>) {
        self.answers.clear();
        self.opened.clear();
        let count = self.transcript.items().len();
        self.list.update(cx, |list, cx| list.reset(count, cx));
        cx.notify();
    }

    fn show(&mut self, changes: Vec<Change>, cx: &mut Context<Self>) {
        for change in changes {
            match change {
                Change::Added => {
                    self.list.update(cx, |list, cx| list.append(1, cx));
                }
                Change::Changed(place) => self.measure(place, cx),
                Change::Grew(place, more) => {
                    // An answer nobody has seen yet gets its text when it is drawn.
                    if let Some(answer) = self.answers.get(&place) {
                        answer.update(cx, |answer, cx| answer.push_str(&more, cx));
                    }
                    self.measure(place, cx);
                }
                Change::CutFrom(place) => {
                    self.answers.retain(|answer, _| *answer < place);
                    self.opened.retain(|tool| *tool < place);
                    self.list.update(cx, |list, cx| {
                        let end = list.item_count();
                        list.splice(place..end, 0, cx)
                    });
                }
            }
        }
        cx.notify();
    }

    /// Its height may be different now.
    fn measure(&self, place: usize, cx: &mut Context<Self>) {
        self.list
            .update(cx, |list, cx| list.remeasure_items(place..place + 1, cx));
    }
}

impl Render for Chat {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .size_full()
            .min_w_0()
            .bg(cx.theme().background)
            .child(self.draw_items(cx))
            .child(
                v_flex()
                    .w_full()
                    .max_w(rems(52.))
                    .mx_auto()
                    .px_4()
                    .pb_4()
                    .gap_3()
                    .children(self.draw_request(cx))
                    .child(self.draw_composer(cx)),
            )
    }
}
