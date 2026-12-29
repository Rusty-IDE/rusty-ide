//! One conversation with the agent.
//!
//! # What it does
//! Shows a [`Conversation`], which knows everything that is said and done, and passes on what the user does. `items.rs` draws the
//! list, `composer.rs` the text field and the bar above, and `requests.rs` what the agent asks.
//!
//! # State it owns
//! Only what is about showing it: the text the user is writing, and which outputs are open.

mod composer;
mod items;
mod requests;

use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

use gpui_kit::{
    component::{
        alert::Alert,
        input::{InputEvent, TextareaState},
        message_scroller::MessageScrollerState,
        text::TextViewState,
        v_flex, ActiveTheme as _,
    },
    *,
};
use rusty_app::chats::{Change, ChatId, Chats, Conversation, Heard};
use tokio::sync::mpsc::Receiver;

use crate::shared::Shared;

/// See the module.
pub struct Chat {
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
    _listens: Task<()>,
    _subscriptions: Vec<Subscription>,
}

/// The list of chats is no longer right.
pub struct ChatListChanged;

impl EventEmitter<ChatListChanged> for Chat {}

impl Chat {
    /// A chat, which is empty until [`Chat::load`].
    pub fn new(
        id: ChatId,
        chats: Arc<dyn Chats>,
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
        text.update(cx, |text, cx| text.focus(window, cx));
        let list = cx.new(|cx| MessageScrollerState::new(0, cx));
        let subscriptions = vec![
            cx.subscribe_in(&text, window, |chat, _, event, window, cx| {
                if matches!(event, InputEvent::PressEnter { shift: false, .. }) {
                    chat.send(window, cx);
                }
            }),
            cx.observe(&list, |_, _, cx| cx.notify()),
            cx.observe(&shared.settings, |chat, _, cx| {
                // Perhaps there is a model now.
                chat.problem = None;
                cx.notify();
            }),
        ];
        let (conversation, heard) = Conversation::new(id, chats, &shared.app);
        Self {
            shared,
            conversation,
            answers: HashMap::new(),
            opened: HashSet::new(),
            list,
            text,
            problem: None,
            _listens: Self::listen(heard, window, cx),
            _subscriptions: subscriptions,
        }
    }

    /// What is said and done in it.
    pub fn conversation(&self) -> &Conversation {
        &self.conversation
    }

    /// Shows what was saved of the chat.
    pub fn load(&self, id: ChatId, chats: Arc<dyn Chats>, cx: &mut Context<Self>) {
        cx.spawn(async move |chat, cx| {
            let saved = chats.load(id).await;
            chat.update(cx, |chat, cx| {
                chat.conversation.show(saved);
                chat.show_all(cx);
            })
        })
        .detach_and_log_err(cx);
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

impl Render for Chat {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .size_full()
            .min_w_0()
            .bg(cx.theme().background)
            .child(self.draw_top(cx))
            .child(self.draw_items(cx))
            .child(
                v_flex()
                    .w_full()
                    .max_w(rems(52.))
                    .mx_auto()
                    .px_4()
                    .pb_4()
                    .gap_3()
                    .children(self.problem.clone().map(|why| Alert::error("problem", why)))
                    .children(self.draw_request(cx))
                    .child(self.draw_composer(cx)),
            )
    }
}
