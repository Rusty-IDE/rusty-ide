//! The chat inside a file.
//!
//! # What it does
//! The user opens a [`Chat`] below the lines they are in. It is a real one, so the agent can do everything there. Only the button in it
//! closes it: while another tab is in front it goes on, and is still there afterwards.
//!
//! # Why it is built this way
//! The editor cannot hold another view. But it can leave rows blank (`lines.rs`), and the chat is drawn over these. A mark in the editor
//! follows the lines while the text changes, and also shows beside the scroll bar where the chat is.
//!
//! # Known weaknesses
//! - There is one in a file at a time.
//! - When the file gets another name, or the app starts again, the chat is no longer in the file, but still in the list of chats.
//! - It is not drawn while its lines are folded.

mod lines;

use std::{cell::Cell, rc::Rc};

use gpui_kit::{
    component::{
        input::{Escape, RopeExt as _},
        ActiveTheme as _, ElementExt as _, WindowExt as _,
    },
    *,
};
use rusty_app::{chats::ChatId, projects::Project};

use crate::{
    mountable::Mountable as _,
    tabs::{
        chat::{Chat, Close, Where},
        Tab as _,
    },
};

use self::lines::{Blank, Lines};

use super::FileTab;

/// How high the chat is at first, and once something was said.
const EMPTY: Rems = Rems(11.);
const FULL: Rems = Rems(28.);

/// It leaves some of the code visible.
const LARGEST_PART: f32 = 0.75;

/// See the module.
pub struct InlineChat {
    id: ChatId,
    pub chat: Entity<Chat>,
    lines: Lines,
    /// How many blank rows the editor has for it.
    rows: Rc<Cell<usize>>,
    _follows: [Subscription; 2],
}

/// The window gives a chat what it needs, so it has to know about each one.
pub struct ChatOpened(pub Entity<Chat>);

impl EventEmitter<ChatOpened> for FileTab {}

impl InlineChat {
    fn height(&self, window: &Window, cx: &App) -> Pixels {
        let is_empty = self.chat.read(cx).is_empty();
        let height = if is_empty { EMPTY } else { FULL };
        height.to_pixels(window.rem_size())
    }
}

impl FileTab {
    /// Opens the chat, or goes to the one that is open. While nothing was said in it, it comes along to other lines.
    pub(super) fn ask_here(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.inline.is_none() {
            self.open_chat(window, cx);
        }
        let Some(inline) = &self.inline else {
            return;
        };
        if inline.chat.read(cx).is_empty() {
            inline.lines.go_to_selection(cx);
            self.text.update(cx, |text, cx| text.refresh_spacers(cx));
        }
        inline.chat.update(cx, |chat, cx| chat.focus(window, cx));
        cx.notify();
    }

    fn open_chat(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(project) = self.project.clone().filter(|_| self.has_text) else {
            return;
        };
        let lines = Lines::selected(&self.text, cx);
        let chat = self.new_chat(&project, lines.clone(), window, cx);
        let id = chat.read(cx).id();
        let rows = Rc::new(Cell::new(0));
        let blank = Blank {
            lines: lines.clone(),
            rows: rows.clone(),
        };
        self.text.update(cx, |text, cx| {
            text.set_spacer_provider(Some(Rc::new(blank)), cx);
        });
        let follows = [
            cx.observe(&chat, |_, _, cx| cx.notify()),
            cx.subscribe_in(&chat, window, |tab, _, _: &Close, window, cx| {
                tab.want_to_close_chat(window, cx);
            }),
        ];
        let path = self.path.clone();
        self.shared.app.state.change(|state| {
            state.inline_chats.insert(id, path);
        });
        cx.emit(ChatOpened(chat.clone()));
        self.inline = Some(InlineChat {
            id,
            chat,
            lines,
            rows,
            _follows: follows,
        });
    }

    fn new_chat(
        &self,
        project: &Project,
        lines: Lines,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<Chat> {
        let file = self.path.strip_prefix(project.folder());
        let file = file.unwrap_or(&self.path).to_owned();
        let spot: Where = Rc::new(move |cx| lines.spot(file.clone(), cx));
        cx.new(|cx| {
            let mut chat = Chat::new(ChatId::new(), project, self.shared.clone(), window, cx);
            chat.in_file(spot, cx);
            chat
        })
    }

    /// Asks first when the agent works.
    fn want_to_close_chat(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let loses = self.inline.as_ref();
        let Some(loses) = loses.and_then(|inline| inline.chat.read(cx).loses(cx)) else {
            self.close_chat(window, cx);
            return;
        };
        let tab = cx.entity();
        window.open_alert_dialog(cx, move |dialog, _, _| {
            let tab = tab.clone();
            dialog
                .confirm()
                .title("Close this chat?")
                .description(loses)
                .ok_text("Close")
                .on_ok(move |_, window, cx| {
                    tab.update(cx, |tab, cx| tab.close_chat(window, cx));
                    true
                })
        });
    }

    pub(super) fn close_chat(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(inline) = self.inline.take() else {
            return;
        };
        inline.chat.update(cx, |chat, cx| chat.unmount(window, cx));
        inline.lines.mark.dispose(cx);
        self.shared.app.state.change(|state| {
            state.inline_chats.remove(&inline.id);
        });
        self.text.update(cx, |text, cx| {
            text.set_spacer_provider(None, cx);
            text.focus(window, cx);
        });
        cx.notify();
    }

    /// Goes to the chat, when the user picked it elsewhere.
    pub(super) fn go_to_chat(&self, window: &mut Window, cx: &mut Context<Self>) {
        let state = &self.shared.app.state;
        let wanted = state.now().show_inline_chat;
        let Some(inline) = self.inline.as_ref().filter(|one| wanted == Some(one.id)) else {
            return;
        };
        state.change(|state| state.show_inline_chat = None);
        let start = inline.lines.range(cx).start;
        self.text.update(cx, |text, cx| {
            let start = text.text().offset_to_position(start);
            text.set_cursor_position(start, window, cx);
        });
        inline.chat.update(cx, |chat, cx| chat.focus(window, cx));
    }

    /// Where the chat begins, from the top of the editor. `None` while its lines are folded.
    fn chat_top(&self, cx: &App) -> Option<Pixels> {
        let text = self.text.read(cx);
        let line = self.inline.as_ref()?.lines.last(cx)?;
        let rows = text.display_map().buffer_line_to_display_row_range(line)?;
        let top = text.text_bounds()?.top() - text.input_bounds().top();
        Some(top + text.scroll_offset().y + text.line_height()? * rows.end as f32)
    }

    /// The chat, over the rows that the editor leaves blank for it.
    pub(super) fn draw_chat(&self, window: &Window, cx: &mut Context<Self>) -> Option<Div> {
        let (inline, top) = (self.inline.as_ref()?, self.chat_top(cx));
        let text = self.text.read(cx);
        let line = text.line_height().unwrap_or(window.line_height());
        let most = text.input_bounds().size.height * LARGEST_PART;
        let height = inline.height(window, cx).min(most);
        let rows = (height / line).ceil() as usize + 1;
        if inline.rows.replace(rows) != rows {
            self.text.update(cx, |text, cx| text.refresh_spacers(cx));
        }
        let around = div()
            .absolute()
            .left(px(48.))
            .right_4()
            .on_prepaint(draw_again_unless_at(top, cx.weak_entity()));
        let Some(top) = top else {
            return Some(around);
        };
        let back = cx.listener(|tab, _: &Escape, window, cx| {
            tab.text.update(cx, |text, cx| text.focus(window, cx));
        });
        let chat = div()
            .size_full()
            .occlude()
            .overflow_hidden()
            .border_1()
            .border_color(cx.theme().primary)
            .rounded(cx.theme().radius)
            .on_action(back)
            .child(inline.chat.clone());
        Some(around.top(top + line / 2.).h(height).child(chat))
    }
}

/// The editor may wrap its lines anew after the chat was put in its place.
fn draw_again_unless_at(
    top: Option<Pixels>,
    tab: WeakEntity<FileTab>,
) -> impl Fn(Bounds<Pixels>, &mut Window, &mut App) {
    move |_, window, cx| {
        let now = tab.read_with(cx, |tab, cx| tab.chat_top(cx));
        if now.is_ok_and(|now| now != top) {
            let tab = tab.clone();
            window.on_next_frame(move |_, cx| drop(tab.update(cx, |_, cx| cx.notify())));
        }
    }
}
