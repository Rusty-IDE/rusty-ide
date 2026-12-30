//! Draws the search.

use std::ops::Range;

use gpui_kit::{
    component::{
        button::{Button, ButtonVariants as _},
        h_flex,
        input::{Input, MoveDown, MoveUp},
        v_flex, ActiveTheme as _, Icon, Selectable as _, Sizable as _,
    },
    prelude::FluentBuilder as _,
    TestSupportExt as _, *,
};
use rusty_app::search::{Line, Wanted};

use crate::{rows::quiet, theme};

use super::{Row, SearchPanel, Switch};

impl SearchPanel {
    fn draw_field(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mut wanted = self.wanted.clone();
        let mut switch = |id, icon: Icon, tip, switch: Switch| {
            Button::new(id)
                .ghost()
                .small()
                .icon(icon)
                .tooltip(tip)
                .selected(*switch(&mut wanted))
                .on_click(cx.listener(move |panel, _, window, cx| panel.flip(switch, window, cx)))
        };
        let case = theme::case_icon();
        let case = switch("search-case", case, "Match case", |one: &mut Wanted| {
            &mut one.case
        });
        let word = theme::word_icon();
        let word = switch("search-word", word, "Whole words only", |one| &mut one.word);
        let pattern = theme::pattern_icon();
        let pattern = switch("search-pattern", pattern, "Regular expression", |one| {
            &mut one.pattern
        });
        v_flex()
            .flex_none()
            .p_2()
            .gap_1()
            .child(Input::new(&self.field).id("search-text").small())
            .child(h_flex().gap_1().child(case).child(word).child(pattern))
    }

    /// What to say when there is no list.
    fn hint(&self) -> Option<String> {
        match &self.found {
            Err(why) => Some(why.clone()),
            Ok(_) if !self.rows.is_empty() || self.wanted.text.trim().is_empty() => None,
            Ok(_) if self.searches.is_some() => Some("Searching…".into()),
            Ok(_) => Some("Nothing found. What Git ignores is not searched.".into()),
        }
    }

    fn draw_row(&self, at: usize, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let line = h_flex()
            .id(("found", at))
            .test_support()
            .w_full()
            .h(rems(1.6))
            .px_3()
            .gap_2()
            .text_sm();
        let row = &self.rows[at];
        let content = match row {
            Row::Heading(text) => return line.child(quiet(text, cx).text_xs()).into_any_element(),
            Row::Name(path) => draw_path(path, cx),
            Row::File(path, count) => {
                draw_path(path, cx).child(quiet(count.to_string(), cx).text_xs())
            }
            Row::Line(_, line) => draw_line(line, cx),
        };
        let (hover, chosen) = (theme.accent, theme.sidebar_accent);
        line.role(Role::Button)
            .cursor_pointer()
            .when(at == self.at, |line| line.bg(chosen))
            .hover(move |line| line.bg(hover))
            .on_click(cx.listener(move |panel, _, _, cx| panel.open(at, cx)))
            .child(content)
            .into_any_element()
    }
}

/// The name, and where it is.
fn draw_path(path: &str, cx: &App) -> Div {
    let (folder, name) = path.rsplit_once('/').unwrap_or(("", path));
    h_flex()
        .w_full()
        .gap_2()
        .child(div().flex_none().child(name.to_owned()))
        .child(
            quiet(folder.to_owned(), cx)
                .flex_1()
                .min_w_0()
                .truncate()
                .text_xs(),
        )
}

/// What was found stands out.
fn draw_line(line: &Line, cx: &App) -> Div {
    let found = HighlightStyle {
        color: Some(cx.theme().primary),
        font_weight: Some(FontWeight::BOLD),
        ..HighlightStyle::default()
    };
    let finds = line.finds.iter().map(|find| (find.clone(), found));
    let text = StyledText::new(line.text.clone()).with_highlights(finds);
    h_flex()
        .w_full()
        .pl_3()
        .gap_2()
        .child(
            quiet(line.number.to_string(), cx)
                .flex_none()
                .min_w(rems(1.8))
                .text_right()
                .text_xs(),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .font_family(cx.theme().mono_font_family.clone())
                .text_xs()
                .child(text),
        )
}

impl Render for SearchPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let draw = cx.processor(|panel, seen: Range<usize>, _, cx| {
            let rows = seen.map(|at| panel.draw_row(at, cx));
            rows.collect::<Vec<_>>()
        });
        let list = uniform_list("found-lines", self.rows.len(), draw)
            .track_scroll(&self.list)
            .flex_1()
            .min_h_0();
        let up = cx.listener(|panel, _: &MoveUp, _, cx| {
            panel.step(-1);
            cx.stop_propagation();
            cx.notify();
        });
        let down = cx.listener(|panel, _: &MoveDown, _, cx| {
            panel.step(1);
            cx.stop_propagation();
            cx.notify();
        });
        v_flex()
            .size_full()
            // The field would take these keys for itself.
            .capture_action(up)
            .capture_action(down)
            .child(self.draw_field(cx))
            .children(self.hint().map(|hint| quiet(hint, cx).p_3().text_sm()))
            .child(list)
    }
}
