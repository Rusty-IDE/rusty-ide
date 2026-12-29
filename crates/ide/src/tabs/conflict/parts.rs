//! Draws the text, part by part.

use gpui_kit::{
    component::{
        button::{Button, ButtonVariants as _},
        h_flex,
        input::Textarea,
        v_flex, ActiveTheme as _, Disableable as _, Sizable as _,
    },
    *,
};
use rusty_app::git::Part;

use super::{
    pick::{shown, Source},
    ConflictTab,
};

/// So many lines of what fits are shown before and after a conflict.
const AROUND: usize = 4;

impl ConflictTab {
    /// Only the parts that are seen are drawn.
    pub(super) fn draw_parts(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let draw = cx.processor(|tab, place: usize, _, cx| match &tab.parts()[place] {
            Part::Fits(text) => tab.draw_fitting(place, text, cx).into_any_element(),
            Part::Differs { yours, theirs } => tab
                .draw_differing(place, (yours, theirs), cx)
                .into_any_element(),
        });
        list(self.list.clone(), draw).flex_1().min_h_0()
    }

    /// What both sides have. Only what is near to a conflict, until the user wants to see all of it.
    fn draw_fitting(&self, place: usize, text: &str, cx: &mut Context<Self>) -> Div {
        let lines: Vec<_> = text.lines().collect();
        let before = if place == 0 { 0 } else { AROUND };
        let is_last = place + 1 == self.parts().len();
        let after = if is_last { 0 } else { AROUND };
        let hidden = lines.len().saturating_sub(before + after);
        if hidden < 2 || self.unfolded.contains(&place) {
            return v_flex().w_full().child(draw_text(shown(text), cx));
        }
        let unfold = Button::new(("unfold", place))
            .ghost()
            .xsmall()
            .label(format!("{hidden} more lines that fit"))
            .on_click(cx.listener(move |tab, _, _, cx| {
                tab.unfolded.insert(place);
                cx.notify();
            }));
        let part = |lines: &[&str]| (!lines.is_empty()).then(|| draw_text(&lines.join("\n"), cx));
        v_flex()
            .w_full()
            .children(part(&lines[..before]))
            .child(h_flex().px_3().py_1().child(unfold))
            .children(part(&lines[before + hidden..]))
    }

    fn draw_differing(
        &self,
        place: usize,
        (yours, theirs): (&str, &str),
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = cx.theme();
        let (mine, other) = (theme.primary.opacity(0.12), theme.success.opacity(0.12));
        let border = theme.border;
        let side = |text: &str, source, id, label, color, cx: &mut Context<Self>| {
            let take = self.draw_take(place, source, (id, label), cx);
            v_flex()
                .flex_1()
                .min_w_0()
                .bg(color)
                .child(h_flex().p_1().child(take))
                .child(draw_text(shown(text), cx))
        };
        h_flex()
            .w_full()
            .items_stretch()
            .my_1()
            .border_y_1()
            .border_color(border)
            .child(side(yours, Source::Yours, "yours", "Take yours", mine, cx))
            .child(self.draw_result(place, cx))
            .child(side(
                theirs,
                Source::Theirs,
                "theirs",
                "Take theirs",
                other,
                cx,
            ))
    }

    fn draw_result(&self, place: usize, cx: &mut Context<Self>) -> Div {
        let both = self.draw_take(place, Source::Both, ("both", "Take both"), cx);
        let result = match &self.picks[place] {
            Some(pick) => div()
                .px_1()
                .pb_1()
                .font_family(cx.theme().mono_font_family.clone())
                .child(
                    Textarea::new(&pick.editor)
                        .aria_label("Result")
                        .disabled(self.is_busy(cx)),
                ),
            None => div()
                .px_3()
                .pb_2()
                .text_sm()
                .text_color(cx.theme().warning)
                .child("Not decided yet"),
        };
        v_flex()
            .flex_1()
            .min_w_0()
            .border_x_1()
            .border_color(cx.theme().border)
            .child(h_flex().p_1().child(both))
            .child(result)
    }

    fn draw_take(
        &self,
        place: usize,
        source: Source,
        (id, label): (&str, &'static str),
        cx: &mut Context<Self>,
    ) -> Button {
        Button::new(SharedString::from(format!("take-{id}-{place}")))
            .outline()
            .xsmall()
            .label(label)
            .disabled(self.is_busy(cx))
            .on_click(cx.listener(move |tab, _, window, cx| tab.pick(place, source, window, cx)))
    }
}

/// Lines of a file. Long ones go on below.
fn draw_text(text: &str, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    div()
        .w_full()
        .px_3()
        .font_family(theme.mono_font_family.clone())
        .text_size(theme.mono_font_size)
        .whitespace_normal()
        .child(text.to_owned())
}
