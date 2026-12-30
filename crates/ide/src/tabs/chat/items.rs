//! Draws the list of what happened in a chat.

use gpui_kit::{
    component::{
        alert::Alert,
        h_flex,
        message_scroller::MessageScroller,
        spinner::Spinner,
        text::{TextView, TextViewState},
        v_flex, ActiveTheme as _, Icon, IconName, Sizable as _,
    },
    prelude::FluentBuilder as _,
    *,
};
use rusty_app::chats::{Item, ToolState, ToolUse};

use super::Chat;

impl Chat {
    pub(super) fn draw_items(&self, cx: &mut Context<Self>) -> AnyElement {
        if self.conversation.items().is_empty() {
            if self.spot.is_some() {
                return div().flex_1().into_any_element();
            }
            let hint =
                "The agent can read and change this project, run commands, and search the web.";
            return v_flex()
                .flex_1()
                .items_center()
                .justify_center()
                .gap_2()
                .child(div().text_xl().child("New chat"))
                .child(
                    div()
                        .text_color(cx.theme().muted_foreground)
                        .px_4()
                        .text_center()
                        .child(hint),
                )
                .into_any_element();
        }
        let draw = cx.processor(|chat, place, _, cx| {
            let item = chat.draw_item(place, cx);
            chat.mark_match(place, item, cx)
        });
        let row = StyleRefinement::default()
            .w_full()
            .max_w(rems(52.))
            .mx_auto()
            .px_4()
            .pb_1();
        div()
            .flex_1()
            .min_h_0()
            .child(
                MessageScroller::new("chat", self.list.clone(), draw)
                    .with_row_style(row)
                    .size_full(),
            )
            .into_any_element()
    }

    fn draw_item(&mut self, place: usize, cx: &mut Context<Self>) -> AnyElement {
        let Some(item) = self.conversation.items().get(place).cloned() else {
            return Empty.into_any_element();
        };
        match item {
            Item::User(text) => said(cx.theme().success, cx.theme().sidebar)
                .child(text)
                .into_any_element(),
            Item::Answer(text) => {
                let answer = self.answer(place, &text, cx);
                let color = cx.theme().primary;
                // Only what the agent says in the end stands out. Both are equally high, because that changes while it works.
                let said = if self.is_last_word(place) {
                    said(color, color.opacity(0.05))
                } else {
                    said(color.opacity(0.3), transparent_black())
                };
                said.child(TextView::new(&answer).selectable(true))
                    .into_any_element()
            }
            Item::Tool(tool) => self.draw_tool(place, tool, cx),
            Item::Note(text) => div()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(text)
                .into_any_element(),
            Item::Problem(text) => Alert::error(("problem", place), text).into_any_element(),
        }
    }

    /// Whether the agent went on after this.
    fn is_last_word(&self, place: usize) -> bool {
        let next = self.conversation.items().get(place + 1);
        !matches!(next, Some(Item::Tool(_) | Item::Answer(_)))
    }

    /// The parsed text of an answer. It is read in the background, so its height can change a moment later.
    fn answer(
        &mut self,
        place: usize,
        text: &str,
        cx: &mut Context<Self>,
    ) -> Entity<TextViewState> {
        if let Some(answer) = self.answers.get(&place) {
            return answer.clone();
        }
        let answer = cx.new(|cx| TextViewState::markdown(text, cx));
        cx.observe(&answer, move |chat, _, cx| chat.measure(place, cx))
            .detach();
        self.answers.insert(place, answer.clone());
        answer
    }

    fn draw_tool(&self, place: usize, tool: ToolUse, cx: &mut Context<Self>) -> AnyElement {
        let is_open = self.opened.contains(&place);
        let arrow = if is_open {
            IconName::ChevronDown
        } else {
            IconName::ChevronRight
        };
        let line = h_flex()
            .id(("tool", place))
            .role(Role::Button)
            .aria_label(format!("{} {}", tool.name, tool.about))
            .aria_expanded(is_open)
            .tab_index(0)
            .gap_2()
            .px_2()
            .py_1()
            .rounded(cx.theme().radius)
            .cursor_pointer()
            .hover(|line| line.bg(cx.theme().accent))
            .on_click(cx.listener(move |chat, _, _, cx| chat.toggle(place, cx)))
            .child(
                Icon::new(arrow)
                    .xsmall()
                    .text_color(cx.theme().muted_foreground),
            )
            .child(tool_state(tool.state, cx))
            .child(div().flex_none().child(tool.name.clone()))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .font_family(cx.theme().mono_font_family.clone())
                    .text_color(cx.theme().muted_foreground)
                    .child(tool.about.clone()),
            );
        v_flex()
            .w_full()
            .text_sm()
            .child(line)
            .when(is_open, |all| all.child(tool_output(place, tool, cx)))
            .into_any_element()
    }

    fn toggle(&mut self, place: usize, cx: &mut Context<Self>) {
        if !self.opened.remove(&place) {
            self.opened.insert(place);
        }
        self.measure(place, cx);
        cx.notify();
    }
}

/// What someone said, with a coloured line on the left.
fn said(line: Hsla, background: Hsla) -> Div {
    div()
        .w_full()
        .my_1()
        .px_3()
        .py_2()
        .border_l(px(3.))
        .border_color(line)
        .bg(background)
}

fn tool_state(state: ToolState, cx: &App) -> AnyElement {
    match state {
        ToolState::Working => Spinner::new().xsmall().into_any_element(),
        ToolState::Done => Icon::new(IconName::Check)
            .xsmall()
            .text_color(cx.theme().success)
            .into_any_element(),
        ToolState::Failed => Icon::new(IconName::Close)
            .xsmall()
            .text_color(cx.theme().danger)
            .into_any_element(),
    }
}

fn tool_output(place: usize, tool: ToolUse, cx: &App) -> impl IntoElement {
    let output = match tool.state {
        _ if !tool.output.is_empty() => tool.output,
        ToolState::Failed => "It was stopped.".into(),
        ToolState::Working | ToolState::Done => {
            "Nothing to show yet. Most tools show their output when the run is over.".into()
        }
    };
    div()
        .id(("output", place))
        .mt_1()
        .ml_6()
        .p_3()
        .max_h(rems(20.))
        .overflow_y_scroll()
        .rounded(cx.theme().radius)
        .bg(cx.theme().muted)
        .font_family(cx.theme().mono_font_family.clone())
        .text_xs()
        .child(output)
}
