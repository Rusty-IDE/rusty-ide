//! Draws everything that is known about the selected step.

use gpui_kit::{
    component::{
        button::{Button, ButtonVariants as _},
        h_flex, v_flex, ActiveTheme as _, IconName, Selectable as _, Sizable as _,
    },
    *,
};
use rusty_app::runs::{words, Content, Row, Section, Step};

use crate::{
    rows::{quiet, wide},
    shared::heading,
};

use super::RunsTab;

impl RunsTab {
    pub(super) fn draw_details(
        &self,
        step: &Step,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let sections: Vec<_> = if self.as_saved {
            let all = Section {
                title: "As it is saved",
                content: Content::Code(step.saved()),
            };
            vec![draw_section(&all, cx)]
        } else {
            let sections = step.sections.iter();
            sections.map(|section| draw_section(section, cx)).collect()
        };
        let details = v_flex()
            .id("step-details")
            .flex_none()
            .overflow_y_scroll()
            .p_4()
            .gap_4()
            .border_color(cx.theme().border);
        let details = if self.is_wide {
            details.w(relative(0.42)).h_full().border_l_1()
        } else {
            details.w_full().h(relative(0.5)).border_t_1()
        };
        details
            .child(self.draw_details_head(step, cx))
            .children(sections)
    }

    fn draw_details_head(&self, step: &Step, cx: &mut Context<Self>) -> impl IntoElement {
        let close = Button::new("close-step")
            .ghost()
            .xsmall()
            .icon(IconName::Close)
            .tooltip("Close")
            .on_click(cx.listener(|tab, _, _, cx| tab.select(None, cx)));
        let as_saved = Button::new("as-saved")
            .ghost()
            .xsmall()
            .label("As saved")
            .tooltip("What the core saved about this step")
            .selected(self.as_saved)
            .on_click(cx.listener(|tab, _, _, cx| {
                tab.as_saved = !tab.as_saved;
                cx.notify();
            }));
        let took = step.took.filter(|took| !took.is_zero());
        let took = took.map(|took| format!(", took {}", words::duration(took)));
        let times = format!(
            "{} after the start{}",
            words::duration(step.from),
            took.unwrap_or_default()
        );
        v_flex()
            .gap_1()
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        wide()
                            .font_weight(FontWeight::BOLD)
                            .child(step.name.clone()),
                    )
                    .child(as_saved)
                    .child(close),
            )
            .child(div().text_sm().child(step.about.clone()))
            .child(quiet(times, cx).text_xs())
    }
}

fn draw_section(section: &Section, cx: &App) -> Div {
    let text = match &section.content {
        Content::Text(text) | Content::Code(text) => Some(text.clone()),
        Content::Rows(_) => None,
    };
    let copy = text.map(|text| {
        Button::new(SharedString::from(format!("copy {}", section.title)))
            .ghost()
            .xsmall()
            .icon(IconName::Copy)
            .tooltip("Copy")
            .on_click(move |_, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
            })
    });
    let content = match &section.content {
        Content::Text(text) => div().text_sm().child(text.clone()),
        Content::Code(text) => draw_code(text, cx),
        Content::Rows(rows) => v_flex().children(rows.iter().map(|row| draw_row(row, cx))),
    };
    let title = h_flex()
        .justify_between()
        .child(heading(section.title, cx))
        .children(copy);
    v_flex().w_full().gap_1().child(title).child(content)
}

fn draw_code(text: &str, cx: &App) -> Div {
    let theme = cx.theme();
    div()
        .w_full()
        .p_2()
        .rounded(theme.radius)
        .bg(theme.muted)
        .font_family(theme.mono_font_family.clone())
        .text_xs()
        .child(text.to_owned())
}

fn draw_row(row: &Row, cx: &App) -> Div {
    let note = (!row.note.is_empty()).then(|| quiet(row.note.clone(), cx).text_xs());
    let first = h_flex()
        .items_start()
        .gap_3()
        .child(quiet(row.name.clone(), cx).w(rems(11.)).flex_none())
        .child(div().flex_1().min_w_0().child(row.value.clone()));
    v_flex()
        .py_1()
        .text_sm()
        .border_b_1()
        .border_color(cx.theme().border)
        .child(first)
        .children(note)
}
