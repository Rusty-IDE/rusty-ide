//! Draws the skills or the workflows.

use gpui_kit::{
    component::{
        alert::Alert,
        button::{Button, ButtonVariants as _},
        h_flex, v_flex, ActiveTheme as _, IconName, Sizable as _,
    },
    *,
};
use rusty_app::library::{Item, Origin};

use crate::shared::heading;

use super::{Kind, LibraryPage, Wanted};

/// The skill of the agent that writes workflows.
const WORKFLOW_AUTHOR: &str = "workflow-author";

impl LibraryPage {
    fn draw_top(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let (title, about) = match self.kind {
            Kind::Skills => (
                "Skills",
                "A skill tells the agent how to do one kind of work. The agent opens the one that fits, or you pick one in a chat.",
            ),
            Kind::Workflows => (
                "Workflows",
                "A workflow is a list of steps for work that you repeat, such as a release. Start one in a chat.",
            ),
        };
        let create = Button::new("new")
            .primary()
            .icon(IconName::Plus)
            .label("New…")
            .on_click(cx.listener(|page, _, window, cx| page.want_new(window, cx)));
        let ask_agent = (self.kind == Kind::Workflows).then(|| {
            let ask = cx.listener(|_, _, _, cx| cx.emit(Wanted::Chat(WORKFLOW_AUTHOR)));
            Button::new("write-with-agent")
                .label("Write one with the agent")
                .on_click(ask)
        });
        v_flex()
            .gap_3()
            .child(div().text_2xl().font_weight(FontWeight::BOLD).child(title))
            .child(div().text_color(cx.theme().muted_foreground).child(about))
            .child(h_flex().gap_2().child(create).children(ask_agent))
    }
}

impl Render for LibraryPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let listed = self.listed(cx);
        let problems = listed.problems.iter().enumerate();
        let problems = problems.map(|(place, why)| Alert::warning(("broken", place), why.clone()));
        let (own, others): (Vec<_>, Vec<_>) = listed
            .items
            .iter()
            .partition(|item| matches!(item.origin, Origin::Project(_)));
        let nothing = own.is_empty().then(|| {
            let muted = cx.theme().muted_foreground;
            div().text_color(muted).child("Nothing yet.")
        });
        let own = draw_items(&own, cx);
        let others = (!others.is_empty()).then(|| {
            let others = draw_items(&others, cx);
            v_flex()
                .gap_1()
                .child(heading("Come with Rusty", cx))
                .children(others)
        });
        let content = v_flex()
            .w_full()
            .max_w(rems(52.))
            .mx_auto()
            .p_6()
            .gap_6()
            .child(self.draw_top(cx))
            .children(problems)
            .child(
                v_flex()
                    .gap_1()
                    .child(heading("In this project", cx))
                    .children(nothing)
                    .children(own),
            )
            .children(others);
        div()
            .id("library")
            .size_full()
            .overflow_y_scroll()
            .child(content)
    }
}

fn draw_items(items: &[&Item], cx: &mut Context<LibraryPage>) -> Vec<AnyElement> {
    let items = items
        .iter()
        .map(|item| draw_item(item, cx).into_any_element());
    items.collect()
}

fn draw_item(item: &Item, cx: &mut Context<LibraryPage>) -> impl IntoElement + use<> {
    let id = SharedString::from(format!("edit-{}", item.name));
    let button = Button::new(id).small();
    let button = match &item.origin {
        Origin::Project(Some(file)) => {
            let file = file.clone();
            let edit = cx.listener(move |_, _, _, cx| cx.emit(Wanted::Edit(file.clone())));
            Some(button.label("Edit").on_click(edit))
        }
        Origin::Rusty => {
            let name = item.name.clone();
            let change = cx.listener(move |page, _, _, cx| page.customize(name.clone(), cx));
            let tooltip = "Makes a copy in this project, which counts instead";
            let button = button.label("Change for this project").tooltip(tooltip);
            Some(button.on_click(change))
        }
        Origin::Project(None) | Origin::RustyOnly => None,
    };
    let muted = cx.theme().muted_foreground;
    h_flex()
        .py_2()
        .gap_4()
        .border_b_1()
        .border_color(cx.theme().border)
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .child(item.title.clone())
                .child(div().text_sm().text_color(muted).child(item.about.clone())),
        )
        .children(button)
}
