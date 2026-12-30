//! Picks a file or folder for what the user types after an `@`.

use std::sync::Arc;

use gpui_kit::{
    component::{
        h_flex,
        input::{Enter, Escape, IndentInline, MoveDown, MoveUp},
        v_flex, ActiveTheme as _, Icon, IconName, Sizable as _,
    },
    prelude::FluentBuilder as _,
    TestSupportExt as _, *,
};
use rusty_app::search::{mention, named, Found, Mention, Search};

use crate::rows::quiet;

use super::Chat;

/// The most that are offered.
const MOST: usize = 8;

/// What the user can pick from now.
pub struct Offered {
    search: Search,
    /// All files and folders. They are read again for each `@`, so that new ones are there.
    all: Option<Arc<[Found]>>,
    reads: Option<Task<()>>,
    found: Vec<Found>,
    /// The one that Enter takes.
    at: usize,
    /// Where the `@` is for which the user wants no offers.
    put_away: Option<usize>,
}

impl Offered {
    pub fn new(search: Search) -> Self {
        Self {
            search,
            all: None,
            reads: None,
            found: Vec::new(),
            at: 0,
            put_away: None,
        }
    }

    fn step(&mut self, by: isize) {
        let next = self.at.checked_add_signed(by);
        self.at = next
            .filter(|next| *next < self.found.len())
            .unwrap_or(self.at);
    }
}

impl Chat {
    fn mention(&self, cx: &App) -> Option<Mention> {
        let text = self.text.read(cx);
        mention(&text.value(), text.cursor())
    }

    /// The user typed something.
    pub(super) fn offer_files(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        let mention = self.mention(cx);
        let offered = &mut self.offered;
        offered.found.clear();
        offered.at = 0;
        let Some(mention) = mention else {
            *offered = Offered::new(offered.search.clone());
            return;
        };
        if offered.put_away == Some(mention.place.start) {
            return;
        }
        if let Some(all) = &offered.all {
            offered.found = named(all, &mention.typed, MOST);
        } else if offered.reads.is_none() {
            let search = offered.search.clone();
            offered.reads = Some(cx.spawn(async move |chat, cx| {
                // Without a list there is nothing to offer, and the user can still type the path.
                let all = search.all().await.unwrap_or_default();
                let shown = chat.update(cx, |chat, cx| {
                    chat.offered.all = Some(all);
                    chat.offer_files(cx);
                });
                // The chat was closed meanwhile.
                drop(shown);
            }));
        }
    }

    fn take_file(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(mention), Some(found)) = (self.mention(cx), self.offered.found.get(at)) else {
            return;
        };
        let written = Mention::written(&found.path);
        self.text.update(cx, |text, cx| {
            text.set_selected_range(mention.place, cx);
            text.replace(written, window, cx);
            text.focus(window, cx);
        });
        self.offer_files(cx);
    }

    /// While something is offered, these keys are for it and not for the text.
    pub(super) fn with_keys_for_files(&self, composer: Div, cx: &mut Context<Self>) -> Div {
        if self.offered.found.is_empty() {
            return composer;
        }
        let up = cx.listener(|chat, _: &MoveUp, _, cx| chat.step_in_files(-1, cx));
        let down = cx.listener(|chat, _: &MoveDown, _, cx| chat.step_in_files(1, cx));
        let enter = cx.listener(|chat, _: &Enter, window, cx| {
            chat.take_file(chat.offered.at, window, cx);
            cx.stop_propagation();
        });
        let tab = cx.listener(|chat, _: &IndentInline, window, cx| {
            chat.take_file(chat.offered.at, window, cx);
            cx.stop_propagation();
        });
        let escape = cx.listener(|chat, _: &Escape, _, cx| {
            chat.offered.put_away = chat.mention(cx).map(|mention| mention.place.start);
            chat.offered.found.clear();
            cx.stop_propagation();
            cx.notify();
        });
        composer
            .capture_action(up)
            .capture_action(down)
            .capture_action(enter)
            .capture_action(tab)
            .capture_action(escape)
    }

    fn step_in_files(&mut self, by: isize, cx: &mut Context<Self>) {
        self.offered.step(by);
        cx.stop_propagation();
        cx.notify();
    }

    pub(super) fn draw_files(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let files = self.offered.found.iter().enumerate();
        let files: Vec<_> = files
            .map(|(at, found)| self.draw_file(at, found, cx))
            .collect();
        (!files.is_empty()).then(|| {
            v_flex()
                .w_full()
                .p_1()
                .bg(cx.theme().popover)
                .border_1()
                .border_color(cx.theme().border)
                .rounded(cx.theme().radius_lg)
                .children(files)
        })
    }

    fn draw_file(
        &self,
        at: usize,
        found: &Found,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let (folder, name) = found.path.rsplit_once('/').unwrap_or(("", &found.path));
        let icon = if found.is_folder {
            IconName::Folder
        } else {
            IconName::File
        };
        let theme = cx.theme();
        let (hover, chosen) = (theme.accent, theme.sidebar_accent);
        h_flex()
            .id(("mention", at))
            .test_support()
            .role(Role::Button)
            .aria_label(found.path.clone())
            .px_2()
            .py_1()
            .gap_2()
            .text_sm()
            .rounded(theme.radius)
            .cursor_pointer()
            .when(at == self.offered.at, |line| line.bg(chosen))
            .hover(move |line| line.bg(hover))
            .on_click(cx.listener(move |chat, _, window, cx| chat.take_file(at, window, cx)))
            .child(Icon::new(icon).small())
            .child(div().flex_none().child(name.to_owned()))
            .child(
                quiet(folder.to_owned(), cx)
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_xs(),
            )
    }
}
