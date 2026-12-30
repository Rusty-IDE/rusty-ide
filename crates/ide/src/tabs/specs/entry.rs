//! Draws the selected entry: what can be done with it, and one of its documents.

use gpui_kit::{
    component::{
        button::{Button, ButtonVariants as _},
        h_flex,
        tab::{Tab, TabBar},
        text::TextView,
        v_flex, ActiveTheme as _, Disableable as _, Sizable as _,
    },
    prelude::FluentBuilder as _,
    *,
};
use rusty_app::specs::{Document, Entry, Step};

use crate::rows::quiet;

use super::{Form, Shown, SpecsTab, Wanted};

impl SpecsTab {
    pub(super) fn draw_entry(&self, entry: &Entry, cx: &mut Context<Self>) -> impl IntoElement {
        let shown = self.shown.as_ref().map(|shown| self.draw_shown(shown, cx));
        v_flex()
            .flex_1()
            .min_w_0()
            .h_full()
            .child(self.draw_about(entry, cx))
            .child(self.draw_documents(entry, cx))
            .child(div().flex_1().min_h_0().children(shown))
    }

    /// The title, with the steps of a change below it.
    fn draw_about(&self, entry: &Entry, cx: &mut Context<Self>) -> impl IntoElement {
        let steps = entry.change().map(|change| {
            let elsewhere = change.branch.as_ref().zip(self.branch(cx));
            let elsewhere = elsewhere.filter(|(its, now)| *its != now);
            let elsewhere = elsewhere.map(|(its, now)| {
                let about = format!("This change belongs to the branch {its}. You are on {now}.");
                let warning = cx.theme().warning;
                div().text_sm().text_color(warning).child(about)
            });
            let steps = Step::ALL.map(|step| draw_step(step, entry, cx));
            v_flex()
                .gap_2()
                .child(h_flex().flex_wrap().gap_2().children(steps))
                .children(elsewhere)
        });
        let title = div().text_lg().font_weight(FontWeight::BOLD);
        v_flex()
            .flex_none()
            .px_6()
            .pt_4()
            .pb_2()
            .gap_3()
            .child(title.child(entry.title.clone()))
            .children(steps)
    }

    /// The names of its documents, and the button for the editor.
    fn draw_documents(&self, entry: &Entry, cx: &mut Context<Self>) -> impl IntoElement {
        let documents = &entry.documents;
        let shown = documents
            .iter()
            .position(|one| Some(one) == self.document());
        let names: Vec<_> = documents.iter().map(|one| one.name.clone()).collect();
        let pick = cx.listener(move |tab, place: &usize, _, cx| {
            tab.see(names[*place].clone(), cx);
        });
        let bar = TabBar::new("spec-documents")
            .underline()
            .selected_index(shown.unwrap_or_default())
            .children(
                documents
                    .iter()
                    .map(Document::label)
                    .map(|name| Tab::new().label(name)),
            )
            .on_click(pick);
        let edit = self.document().map(|document| {
            let file = document.file.clone();
            let edit = cx.listener(move |_, _, _, cx| cx.emit(Wanted::Edit(file.clone())));
            Button::new("edit-document")
                .small()
                .label("Edit")
                .on_click(edit)
        });
        h_flex()
            .flex_none()
            .px_6()
            .gap_4()
            .child(div().flex_1().min_w_0().child(bar))
            .children(edit)
    }

    fn draw_shown(&self, shown: &Shown, cx: &mut Context<Self>) -> impl IntoElement {
        let text = match (&shown.text, &shown.form) {
            (Err(why), _) => quiet(why.clone(), cx).into_any_element(),
            (Ok(_), Form::Text(text)) => TextView::new(text).selectable(true).into_any_element(),
            (Ok(_), Form::Tasks { tasks, open }) => {
                self.draw_tasks(tasks, open.as_ref(), cx).into_any_element()
            }
        };
        // Each document keeps the place where the user was.
        div()
            .id(SharedString::from(shown.file.display().to_string()))
            .size_full()
            .overflow_y_scroll()
            .px_6()
            .py_4()
            .child(div().max_w(rems(56.)).child(text))
    }
}

/// What usually comes next stands out.
fn draw_step(step: Step, entry: &Entry, cx: &mut Context<SpecsTab>) -> Button {
    let why_not = step.why_not(entry);
    let folder = entry.folder.clone();
    let take = cx.listener(move |tab, _, _, cx| tab.take(step, &folder, cx));
    Button::new(step.label())
        .small()
        .label(step.label())
        .when(Step::next(entry) == Some(step), Button::primary)
        .disabled(why_not.is_some())
        .tooltip(why_not.unwrap_or(step.about()))
        .on_click(take)
}
