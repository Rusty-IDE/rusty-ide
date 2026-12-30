//! One chat that the user looks at.

use std::{mem::take, sync::Arc};

use rusty_core::protocol::{RunEvent, SavedEvent, Update};
use tokio::sync::mpsc::{channel, Receiver, Sender};

use crate::{
    intelligence::Crew,
    models::{Models, PickedModel},
    saved::Saved,
    settings::Settings,
    state::SharedState,
    RustyApp,
};

use super::{
    command::{self, Kind},
    recipe::written,
    user::Reply,
    Ask, Change, ChatId, Chats, GoalWish, Heard, Item, Loaded, Message, News, Pace, Request, Spot,
    Steer, Transcript, Wish, Work,
};

/// How much a run may tell before it waits for the window.
const WAITING_NEWS: usize = 256;

/// What was said, what the agent asks, and what the user can do. Everything that changes it says what is different.
pub struct Conversation {
    pub(super) id: ChatId,
    pub(super) chats: Arc<dyn Chats>,
    models: Arc<dyn Models>,
    settings: Arc<dyn Saved<Settings>>,
    state: SharedState,
    /// What the user wants for the next message. Whether that is possible is checked when it is sent.
    pub wish: Wish,
    /// Where in a file the user writes the next message. Only an inline chat has one.
    pub spot: Option<Spot>,
    /// The model of this chat, once it has one.
    model: Option<PickedModel>,
    work: Work,
    transcript: Transcript,
    requests: Vec<Request>,
    pub(super) pace: Pace,
    /// Whether the run is there. Before that it cannot be steered.
    pub(super) is_started: bool,
    /// What the user wanted before the run was there.
    pub(super) early: Option<Steer>,
    /// Where the runs of this chat tell what happens.
    tell: Sender<Heard>,
}

impl Conversation {
    /// An empty one. What comes out of the receiver has to be given to [`Conversation::hear`].
    pub fn new(id: ChatId, chats: Arc<dyn Chats>, app: &RustyApp) -> (Self, Receiver<Heard>) {
        let (tell, heard) = channel(WAITING_NEWS);
        let conversation = Self {
            id,
            chats,
            models: app.models.clone(),
            settings: app.settings.clone(),
            state: app.state.clone(),
            wish: Wish::default(),
            spot: None,
            model: None,
            work: Work::default(),
            transcript: Transcript::default(),
            requests: Vec::new(),
            pace: Pace::Quiet,
            is_started: false,
            early: None,
            tell,
        };
        (conversation, heard)
    }

    /// Everything to show, from top to bottom.
    pub fn items(&self) -> &[Item] {
        self.transcript.items()
    }

    /// Whether the agent works, or holds in the middle of its work.
    pub fn is_working(&self) -> bool {
        self.pace != Pace::Quiet
    }

    /// Whether the agent works, and whether it holds.
    pub fn pace(&self) -> Pace {
        self.pace
    }

    /// Who answers the next message: the model of this chat, or the usual one when it has none or its own is gone.
    pub fn model(&self) -> Option<PickedModel> {
        let is_there = |picked: &PickedModel| match picked {
            PickedModel::Auto => true,
            PickedModel::One(model) => {
                self.models.provider(&model.provider).is_ok() && !self.state.now().is_gone(model)
            }
        };
        let own = self.model.clone().filter(is_there);
        own.or_else(|| self.settings.now().model)
    }

    /// Picks who answers from now on in this chat. The first one the user picks is also the usual one.
    pub fn pick_model(&mut self, picked: PickedModel) -> Result<(), String> {
        self.model = Some(picked.clone());
        if self.settings.now().model.is_some() {
            return Ok(());
        }
        self.settings
            .change(Box::new(move |settings| settings.model = Some(picked)))
    }

    /// What the agent works on.
    pub fn work(&self) -> &Work {
        &self.work
    }

    /// Why this cannot be wished for now, for the user.
    pub fn why_not(&self, wish: &Wish) -> Option<&'static str> {
        let open = self.state.now().changes.remove(&self.id);
        wish.why_not(&self.work, open.as_deref())
    }

    /// What the user has to answer first. The next one follows.
    pub fn asks(&self) -> Option<&Ask> {
        self.requests.first().map(Request::ask)
    }

    /// Shows a chat as it was saved, or why that did not work. All of it is different then.
    pub fn show(&mut self, saved: Result<Loaded, String>) {
        match saved {
            Ok(saved) => {
                self.transcript = saved.transcript;
                self.work.update(saved.work);
                self.wish.mode = saved.mode;
                self.model = saved.model;
            }
            Err(why) => drop(self.transcript.add(Item::Problem(why))),
        }
    }

    /// Sends what the user wrote: as the answer when the agent asks a question, and as a message otherwise. The error is for
    /// the user, and nothing was sent then.
    pub fn say(&mut self, text: String) -> Result<Vec<Change>, String> {
        let mut requests = self.requests.iter();
        if let Some(question) = requests.position(|request| request.ask().or_write.is_some()) {
            let question = self.requests.remove(question);
            question.answer(Reply::Text(text.clone()));
        } else {
            return self.send(text);
        }
        Ok(vec![self.transcript.add(Item::User(text))])
    }

    fn send(&mut self, text: String) -> Result<Vec<Change>, String> {
        let model = self.model().ok_or("Pick a model first.")?;
        let crew = Crew::new(model, &self.settings.now(), self.models.as_ref())?;
        let (text, wish) = self.understood(text)?;
        self.work.put_away_finished();
        let message = Message {
            chat: self.id,
            text: text.clone(),
            crew,
            wish,
            spot: self.spot.clone(),
        };
        // It stays the model of this chat, also when the usual one changes.
        self.model = Some(message.crew.picked.clone());
        self.chats.say(message, self.tell.clone());
        if !self.is_working() {
            self.pace = Pace::Working;
            self.is_started = false;
            self.early = None;
        }
        Ok(vec![self.transcript.add(Item::User(text))])
    }

    /// What the message is without a command, and what the user wants with it.
    fn understood(&self, text: String) -> Result<(String, Wish), String> {
        if self.spot.is_some() {
            // It has no commands. What begins with a "/" may well be code.
            return Ok((text, self.wish.only_mode()));
        }
        let command = command::read(&text)?;
        if self.is_working() {
            // It joins the run, which goes on as it began.
            return match command {
                Some(_) => Err("Wait until the agent is done, or stop it first.".into()),
                None => Ok((text, self.wish.only_mode())),
            };
        }
        let mut wish = self.wish.clone();
        let text = match command {
            None => text,
            Some((Kind::Goal, goal)) => {
                wish.goal = Some(GoalWish::Set);
                goal
            }
            Some((Kind::Investigate, question)) => {
                wish.skill = Some("investigation".into());
                question
            }
        };
        match self.why_not(&wish) {
            Some(why) => Err(why.into()),
            None => Ok((text, wish)),
        }
    }

    /// Picks an answer to what is asked first.
    pub fn pick(&mut self, choice: usize) -> Vec<Change> {
        let picked = self.asks().and_then(|ask| ask.choices.get(choice));
        let Some(reply) = picked.map(|choice| choice.reply.clone()) else {
            return vec![];
        };
        self.requests.remove(0).answer(reply.clone());
        match reply {
            Reply::Text(text) => vec![self.transcript.add(Item::User(text))],
            Reply::Approval(_) => vec![],
        }
    }

    /// Something happened.
    pub fn hear(&mut self, heard: Heard) -> Vec<Change> {
        let changes = match heard.0 {
            News::Update(update) => self.updated(&update),
            News::Asked(request) => {
                self.requests.push(request);
                vec![]
            }
            News::AutoAnswered(note) => vec![self.transcript.add(Item::Note(note))],
            News::Works(work) => {
                // The run took in what the user wished for.
                self.wish = self.wish.only_mode();
                self.work.update(work);
                vec![]
            }
            News::NotStarted(why) => {
                self.pace = Pace::Quiet;
                vec![self.transcript.add(Item::Problem(why))]
            }
            News::Over(outcome, saved) => {
                self.pace = Pace::Quiet;
                let mut entries = vec![];
                if let Some(mut saved) = saved {
                    entries = take(&mut saved.entries);
                    self.work.update((*saved).into());
                }
                let mut changes = self.transcript.over(&outcome, &entries);
                changes.push(Change::ChatList);
                changes
            }
        };
        self.requests.retain(Request::is_open);
        changes
    }

    fn updated(&mut self, update: &Update) -> Vec<Change> {
        let mut changes = self.transcript.hear(update);
        let Update::Saved(SavedEvent { event, .. }) = update else {
            return changes;
        };
        match event {
            // From now on the chat is saved.
            RunEvent::LetIn(_) => {
                changes.push(Change::ChatList);
                self.is_started = true;
                if let Some(how) = self.early.take() {
                    self.steer(how);
                }
            }
            RunEvent::Paused => self.pace = Pace::Paused,
            RunEvent::Resumed => self.pace = Pace::Working,
            RunEvent::MessagesReturned(messages) => {
                let note =
                    "The run ended before it read your last message. It is back in the text field.";
                changes.push(self.transcript.add(Item::Note(note.into())));
                let texts: Vec<_> = messages.iter().map(|(_, one)| written(one)).collect();
                changes.push(Change::NotRead(texts.join("\n\n")));
            }
            _ => {}
        }
        changes
    }
}
