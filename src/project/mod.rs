//! The window: a start page until a folder is open, then its chats.
//!
//! `welcome.rs` draws the start page, `chat_list.rs` the list of chats, and `model_picker.rs` lets the user pick a model.
//!
//! # State it owns
//! The settings, the open project, and every chat that was opened in it. A chat stays here while the app runs, because its
//! run would stop without it.

mod chat_list;
mod model_picker;
mod welcome;

use std::{collections::HashMap, path::PathBuf};

use gpui_kit::{
    component::{h_flex, v_flex, ActiveTheme as _, TitleBar, WindowExt as _},
    *,
};
use rusty_core::protocol::ConversationId;
use uuid::Uuid;

use crate::{
    agent::{Agents, ChatSummary, Project},
    chat::{Chat, ChatEvent},
    settings::Settings,
};

use self::model_picker::ModelPicker;

/// See the module.
pub struct MainWindow {
    agents: Agents,
    settings: Entity<Settings>,
    place: Place,
}

/// What the window shows.
enum Place {
    /// The start page, with the reason when a folder could not be opened.
    Start(Option<String>),
    /// This folder is being opened.
    Opening(PathBuf),
    Project(Box<OpenProject>),
}

struct OpenProject {
    project: Project,
    /// The saved chats, the one used last first.
    saved: Vec<ChatSummary>,
    /// Every chat that was opened, by its id.
    chats: HashMap<ConversationId, OpenChat>,
    /// The one that is shown.
    shown: ConversationId,
}

struct OpenChat {
    chat: Entity<Chat>,
    _subscriptions: [Subscription; 2],
}

impl MainWindow {
    /// The window, which opens `folder` when there is one.
    pub fn new(
        agents: Agents,
        settings: Settings,
        folder: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut main = Self {
            agents,
            settings: cx.new(|_| settings),
            place: Place::Start(None),
        };
        if let Some(folder) = folder {
            main.open(folder, window, cx);
        }
        main
    }

    /// Lets the user pick a folder, and opens it.
    fn pick_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Open".into()),
        });
        cx.spawn_in(window, async move |main, cx| {
            if let Ok(Ok(Some(folders))) = picked.await {
                main.update_in(cx, |main, window, cx| {
                    for folder in folders {
                        main.open(folder, window, cx);
                    }
                })?;
            }
            anyhow::Ok(())
        })
        .detach_and_log_err(cx);
    }

    fn open(&mut self, folder: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        // The same folder has one name, however the user got there.
        let folder = folder.canonicalize().unwrap_or(folder);
        self.place = Place::Opening(folder.clone());
        cx.notify();
        let opened = self.agents.open(folder);
        cx.spawn_in(window, async move |main, cx| {
            let opened = opened.await;
            main.update_in(cx, |main, window, cx| match opened {
                Ok(project) => main.show(project, window, cx),
                Err(why) => {
                    main.place = Place::Start(Some(why));
                    cx.notify();
                }
            })
        })
        .detach_and_log_err(cx);
    }

    fn show(&mut self, project: Project, window: &mut Window, cx: &mut Context<Self>) {
        self.change_settings(cx, |settings| settings.opened(project.folder()));
        self.place = Place::Project(Box::new(OpenProject {
            project,
            saved: Vec::new(),
            chats: HashMap::new(),
            shown: ConversationId(Uuid::nil()),
        }));
        self.new_chat(window, cx);
        self.list_chats(cx);
    }

    fn change_settings(&self, cx: &mut Context<Self>, change: impl FnOnce(&mut Settings)) {
        self.settings.update(cx, |settings, cx| {
            change(settings);
            if let Err(problem) = settings.save() {
                eprintln!("The settings could not be saved: {problem}");
            }
            cx.notify();
        });
    }

    fn new_chat(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_chat(ConversationId(Uuid::new_v4()), window, cx);
    }

    fn open_chat(&mut self, id: ConversationId, window: &mut Window, cx: &mut Context<Self>) {
        let Place::Project(open) = &mut self.place else {
            return;
        };
        open.shown = id;
        cx.notify();
        if open.chats.contains_key(&id) {
            return;
        }
        let (project, settings) = (open.project.clone(), self.settings.clone());
        let chat = cx.new(|cx| Chat::new(id, project, settings, window, cx));
        if open.saved.iter().any(|saved| saved.conversation == id) {
            chat.update(cx, |chat, cx| chat.load(cx));
        }
        let subscriptions = [
            cx.subscribe_in(&chat, window, |main, _, event, window, cx| match event {
                ChatEvent::ListChanged => main.list_chats(cx),
                ChatEvent::PickModel => main.pick_model(window, cx),
            }),
            // The list shows whether the agent works.
            cx.observe(&chat, |_, _, cx| cx.notify()),
        ];
        let chat = OpenChat {
            chat,
            _subscriptions: subscriptions,
        };
        open.chats.insert(id, chat);
    }

    /// Reads the list of chats again.
    fn list_chats(&self, cx: &mut Context<Self>) {
        let Place::Project(open) = &self.place else {
            return;
        };
        let folder = open.project.folder().to_owned();
        let chats = open.project.chats();
        cx.spawn(async move |main, cx| {
            let chats = chats.await.map_err(anyhow::Error::msg)?;
            main.update(cx, |main, cx| {
                // The user may have opened another folder in the meantime.
                if let Place::Project(open) = &mut main.place {
                    if open.project.folder() == folder {
                        open.saved = chats;
                        cx.notify();
                    }
                }
            })
        })
        .detach_and_log_err(cx);
    }

    fn pick_model(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Place::Project(open) = &self.place else {
            return;
        };
        let project = open.project.clone();
        let chosen = self.settings.read(cx).model.clone();
        let picker = cx.new(|cx| ModelPicker::new(project, chosen, window, cx));
        cx.subscribe_in(&picker, window, |main, _, model, window, cx| {
            let model = model.clone();
            main.change_settings(cx, |settings| settings.model = Some(model));
            window.close_dialog(cx);
        })
        .detach();
        window.open_dialog(cx, move |dialog, _, _| {
            dialog.title("Model").w(px(440.)).child(picker.clone())
        });
    }
}

impl Render for MainWindow {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let title = match &self.place {
            Place::Project(open) => name_of(open.project.folder()),
            Place::Start(_) | Place::Opening(_) => "Rusty IDE".into(),
        };
        let page = match &self.place {
            Place::Start(problem) => self.draw_start(problem.as_deref(), cx),
            Place::Opening(folder) => welcome::draw_opening(folder),
            Place::Project(open) => h_flex()
                .flex_1()
                .min_h_0()
                .items_stretch()
                .child(chat_list::draw(open, cx))
                .children(open.chats.get(&open.shown).map(|open| open.chat.clone()))
                .into_any_element(),
        };
        v_flex()
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(TitleBar::new().child(div().text_sm().child(title)))
            .child(page)
    }
}

/// The last part of a path.
fn name_of(folder: &std::path::Path) -> String {
    let name = folder.file_name().unwrap_or(folder.as_os_str());
    name.to_string_lossy().into_owned()
}
