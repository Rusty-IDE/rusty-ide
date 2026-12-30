//! One conversation with the agent.
//!
//! # What it does
//! Shows a [`Conversation`], which knows everything that is said and done, and passes on what the user does. `tab.rs`
//! says what it is as a tab, and `view.rs` draws it: with `items.rs` for the list, `composer.rs` for the text field, `top.rs`
//! for the bar above, `pickers.rs` for what is in that bar, `commands.rs` for what fits a "/", `plan.rs` and `goal.rs` for how far the work
//! is, `requests.rs` for what the agent asks, and `changes.rs` for what it changed.
//!
//! # State it owns
//! Only what is about showing it: the text the user is writing, and which outputs are open.

mod changes;
mod commands;
mod composer;
mod goal;
mod items;
mod pickers;
mod plan;
mod requests;
mod tab;
mod top;
mod view;

use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

use gpui_kit::{
    component::{
        input::{InputEvent, TextareaState},
        message_scroller::MessageScrollerState,
        text::TextViewState,
    },
    *,
};
use rusty_app::{
    chats::{Change, ChatId, Chats, Conversation, Heard},
    projects::Project,
};
use tokio::sync::mpsc::Receiver;

use crate::{shared::Shared, tabs::changes::Decide};

/// See the module.
pub struct Chat {
    id: ChatId,
    chats: Arc<dyn Chats>,
    shared: Shared,
    conversation: Conversation,
    /// The parsed Markdown of answers, by their place in the list.
    answers: HashMap<usize, Entity<TextViewState>>,
    /// The tools whose output the user opened, by their place.
    opened: HashSet<usize>,
    list: Entity<MessageScrollerState>,
    text: Entity<TextareaState>,
    /// Why the message was not sent.
    problem: Option<String>,
    decide: Entity<Decide>,
    /// Whether the whole plan is shown, or only how far it is.
    plan_is_open: bool,
    _listens: Task<()>,
    _subscriptions: Vec<Subscription>,
}

/// The list of chats is no longer right.
pub struct ChatListChanged;

/// The user wants to see what the agent changed.
pub struct ShowChanges;

/// The user wants to see step by step what the agent did.
pub struct ShowRun;

impl EventEmitter<ChatListChanged> for Chat {}
impl EventEmitter<ShowChanges> for Chat {}
impl EventEmitter<ShowRun> for Chat {}

impl Chat {
    /// A chat, which is empty until [`Chat::load`].
    pub fn new(
        id: ChatId,
        project: &Project,
        shared: Shared,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let text = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(2, 12)
                .submit_on_enter(true)
                .placeholder("Message the agent…")
        });
        let list = cx.new(|cx| MessageScrollerState::new(0, cx));
        let subscriptions = vec![
            cx.subscribe_in(&text, window, |chat, _, event, window, cx| {
                if matches!(event, InputEvent::PressEnter { shift: false, .. }) {
                    chat.send(window, cx);
                }
            }),
            cx.observe(&shared.state, |chat, _, cx| chat.follow_undone(cx)),
            cx.observe(&list, |_, _, cx| cx.notify()),
            cx.observe(&shared.settings, |chat, _, cx| {
                // Perhaps there is a model now.
                chat.problem = None;
                cx.notify();
            }),
        ];
        let (conversation, heard) = Conversation::new(id, project.chats().clone(), &shared.app);
        let decide = cx.new(|cx| Decide::new(id, project, shared.clone(), cx));
        Self {
            id,
            chats: project.chats().clone(),
            shared,
            conversation,
            answers: HashMap::new(),
            opened: HashSet::new(),
            list,
            text,
            problem: None,
            decide,
            plan_is_open: true,
            _listens: Self::listen(heard, window, cx),
            _subscriptions: subscriptions,
        }
    }

    /// Goes on with this skill, as if the user had picked it.
    pub fn pick_skill(&mut self, name: &str, cx: &mut Context<Self>) {
        self.conversation.wish.skill = Some(name.into());
        cx.notify();
    }

    /// Puts a text into the field, as if the user had written it.
    pub fn write(&self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let text = text.to_owned();
        self.text
            .update(cx, |field, cx| field.set_value(text, window, cx));
    }

    /// Shows what was saved of the chat.
    pub fn load(&self, cx: &mut Context<Self>) {
        let (id, chats) = (self.id, self.chats.clone());
        cx.spawn(async move |chat, cx| {
            let saved = chats.load(id).await;
            chat.update(cx, |chat, cx| {
                chat.conversation.show(saved);
                chat.show_all(cx);
            })
        })
        .detach_and_log_err(cx);
    }

    /// Shows that the work was undone.
    fn follow_undone(&self, cx: &mut Context<Self>) {
        if self.shared.state.read(cx).undone.contains(&self.id) {
            self.shared.app.state.change(|state| {
                state.undone.remove(&self.id);
            });
            self.load(cx);
        }
        cx.notify();
    }

    /// Sends what the user wrote.
    fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.text.read(cx).value().trim().to_owned();
        if text.is_empty() {
            return;
        }
        cx.notify();
        match self.conversation.say(text) {
            Ok(changes) => {
                self.problem = None;
                self.show(changes, window, cx);
                self.text
                    .update(cx, |field, cx| field.set_value("", window, cx));
                self.list.update(cx, |list, cx| list.scroll_to_end(cx));
            }
            Err(why) => self.problem = Some(why),
        }
    }

    /// Picks an answer to what the agent asks.
    fn pick(&mut self, choice: usize, window: &mut Window, cx: &mut Context<Self>) {
        let changes = self.conversation.pick(choice);
        self.show(changes, window, cx);
    }

    fn listen(mut heard: Receiver<Heard>, window: &mut Window, cx: &mut Context<Self>) -> Task<()> {
        cx.spawn_in(window, async move |chat, cx| {
            while let Some(first) = heard.recv().await {
                let told = chat.update_in(cx, |chat, window, cx| {
                    let mut changes = chat.conversation.hear(first);
                    // Everything that waits is shown at once, so a fast model does not draw the window for every word.
                    while let Ok(more) = heard.try_recv() {
                        changes.extend(chat.conversation.hear(more));
                    }
                    chat.show(changes, window, cx);
                });
                if told.is_err() {
                    return;
                }
            }
        })
    }

    /// Draws the whole chat again.
    fn show_all(&mut self, cx: &mut Context<Self>) {
        self.answers.clear();
        self.opened.clear();
        let count = self.conversation.items().len();
        self.list.update(cx, |list, cx| list.reset(count, cx));
        cx.notify();
    }

    fn show(&mut self, changes: Vec<Change>, window: &mut Window, cx: &mut Context<Self>) {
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
                Change::NotRead(text) => self.put_back(text, window, cx),
                Change::ChatList => cx.emit(ChatListChanged),
            }
        }
        cx.notify();
    }

    /// Puts a message that was not read before what the user is writing now.
    fn put_back(&self, text: String, window: &mut Window, cx: &mut Context<Self>) {
        self.text.update(cx, |field, cx| {
            let written = field.value();
            let text = [text.as_str(), written.as_ref()].join("\n\n");
            field.set_value(text.trim_end().to_owned(), window, cx);
        });
    }

    /// Its height may be different now.
    fn measure(&self, place: usize, cx: &mut Context<Self>) {
        self.list
            .update(cx, |list, cx| list.remeasure_items(place..place + 1, cx));
    }
}
