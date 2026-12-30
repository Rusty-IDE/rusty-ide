//! One conversation with the agent.
//!
//! # What it does
//! Shows a [`Conversation`], which knows everything that is said and done, and passes on what the user does. `tab.rs`
//! says what it is as a tab, and `view.rs` draws it: with `items.rs` for the list, `composer.rs` for the text field, `top.rs`
//! for the bar above, `pickers.rs` for what is in that bar, `commands.rs` for what fits a "/", `mention.rs` for the files that fit an "@", `plan.rs` and `goal.rs` for how far the work
//! is, `requests.rs` for what the agent asks, and `changes.rs` for what it changed.
//! `search.rs` finds a text in it, and `in_file.rs` is for a chat that is in a file, and not a tab.
//!
//! # State it owns
//! Only what is about showing it: the text the user is writing, and which outputs are open.

mod changes;
mod commands;
mod composer;
mod goal;
mod in_file;
mod items;
mod mention;
mod pickers;
mod plan;
mod requests;
mod search;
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

pub use self::in_file::{Close, Where};

use crate::{
    model_picker::{Among, ModelPicker},
    shared::Shared,
    tabs::changes::Decide,
};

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
    /// The files for what the user types after an `@`.
    offered: mention::Offered,
    model: Entity<ModelPicker>,
    /// Why the message was not sent.
    problem: Option<String>,
    decide: Entity<Decide>,
    search: Option<search::Search>,
    /// Where in a file it is, if it is in one.
    spot: Option<Where>,
    /// Whether the whole plan is shown, or only how far it is.
    plan_is_open: bool,
    _listens: Task<()>,
    follows: Vec<Subscription>,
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
        let text = composer::message_field(window, cx);
        let list = cx.new(|cx| MessageScrollerState::new(0, cx));
        let (conversation, heard) = Conversation::new(id, project.chats().clone(), &shared.app);
        let model = cx.new(|cx| {
            let picked = conversation.model();
            ModelPicker::new(Among::ModelsAndAuto, picked, shared.clone(), window, cx)
        });
        let decide = cx.new(|cx| Decide::new(id, project, shared.clone(), cx));
        let mut chat = Self {
            id,
            chats: project.chats().clone(),
            shared,
            conversation,
            answers: HashMap::new(),
            opened: HashSet::new(),
            list,
            text,
            offered: mention::Offered::new(project.search().clone()),
            model,
            problem: None,
            decide,
            search: None,
            spot: None,
            plan_is_open: true,
            _listens: Self::listen(heard, window, cx),
            follows: Vec::new(),
        };
        chat.follows = chat.follow_parts(window, cx);
        chat
    }

    /// Listens to its parts, and to what may change elsewhere.
    fn follow_parts(&self, window: &mut Window, cx: &mut Context<Self>) -> Vec<Subscription> {
        vec![
            cx.subscribe_in(&self.model, window, Self::model_picked),
            cx.subscribe_in(
                &self.text,
                window,
                |chat, _, event, window, cx| match event {
                    InputEvent::PressEnter { shift: false, .. } => chat.send(window, cx),
                    InputEvent::Change => chat.offer_files(cx),
                    _ => {}
                },
            ),
            cx.observe_in(&self.shared.state, window, |chat, _, window, cx| {
                chat.follow_undone(window, cx);
                chat.show_model(window, cx);
            }),
            cx.observe(&self.list, |_, _, cx| cx.notify()),
            cx.observe_in(&self.shared.settings, window, |chat, _, window, cx| {
                // Perhaps there is a model now.
                chat.problem = None;
                chat.show_model(window, cx);
            }),
        ]
    }

    pub fn id(&self) -> ChatId {
        self.id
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
    pub fn load(&self, window: &mut Window, cx: &mut Context<Self>) {
        let (id, chats) = (self.id, self.chats.clone());
        cx.spawn_in(window, async move |chat, cx| {
            let saved = chats.load(id).await;
            chat.update_in(cx, |chat, window, cx| {
                chat.conversation.show(saved);
                chat.show_model(window, cx);
                chat.show_all(cx);
            })
        })
        .detach_and_log_err(cx);
    }

    /// Shows that the work was undone.
    fn follow_undone(&self, window: &mut Window, cx: &mut Context<Self>) {
        if self.shared.state.read(cx).undone.contains(&self.id) {
            self.shared.app.state.change(|state| {
                state.undone.remove(&self.id);
            });
            self.load(window, cx);
        }
    }

    /// Sends what the user wrote.
    fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.text.read(cx).value().trim().to_owned();
        if text.is_empty() {
            return;
        }
        cx.notify();
        self.look_where(cx);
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
        self.look_for_matches(cx);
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
        self.look_for_matches(cx);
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
