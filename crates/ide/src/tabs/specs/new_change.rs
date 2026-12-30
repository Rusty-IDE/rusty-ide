//! The form for a new change.

use std::path::PathBuf;

use gpui_kit::{
    component::{
        button::{Button, ButtonVariants as _},
        checkbox::Checkbox,
        h_flex,
        input::{Input, InputState, Textarea, TextareaState},
        v_flex, ActiveTheme as _, Disableable as _,
    },
    *,
};
use rusty_app::specs::{NewChange, Specs};

use crate::shared::field;

/// The change is there. This is its folder.
pub struct Begun(pub PathBuf);

/// See the module.
pub struct NewChangeForm {
    specs: Specs,
    place: PathBuf,
    title: Entity<InputState>,
    why: Entity<TextareaState>,
    /// `None` where there is no Git.
    on_branch: Option<bool>,
    works: bool,
    problem: Option<String>,
}

impl EventEmitter<Begun> for NewChangeForm {}

impl NewChangeForm {
    pub fn new(
        specs: Specs,
        place: PathBuf,
        on_branch: Option<bool>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let title = cx.new(|cx| InputState::new(window, cx).placeholder("Albums for photos"));
        title.update(cx, |title, cx| title.focus(window, cx));
        Self {
            specs,
            place,
            title,
            why: cx.new(|cx| TextareaState::new(window, cx).auto_grow(3, 10)),
            on_branch,
            works: false,
            problem: None,
        }
    }

    fn begin(&mut self, cx: &mut Context<Self>) {
        if self.works {
            return;
        }
        self.works = true;
        self.problem = None;
        let new = NewChange {
            title: self.title.read(cx).value().to_string(),
            why: self.why.read(cx).value().to_string(),
            on_branch: self.on_branch == Some(true),
        };
        let (specs, place) = (self.specs.clone(), self.place.clone());
        cx.spawn(async move |form, cx| {
            let begun = specs.begin(place, new).await;
            form.update(cx, |form, cx| {
                form.works = false;
                match begun {
                    Ok(folder) => cx.emit(Begun(folder)),
                    Err(why) => form.problem = Some(why),
                }
                cx.notify();
            })
        })
        .detach_and_log_err(cx);
        cx.notify();
    }
}

impl Render for NewChangeForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let hint = "In a few sentences. The agent asks you what is missing.";
        let branch = self.on_branch.map(|is_on| {
            Checkbox::new("on-branch")
                .label("Build it on a Git branch of its own")
                .checked(is_on)
                .on_change(cx.listener(|form, is_on: &bool, _, cx| {
                    form.on_branch = Some(*is_on);
                    cx.notify();
                }))
        });
        let problem = self.problem.clone();
        let problem = problem.map(|why| div().text_sm().text_color(cx.theme().danger).child(why));
        let begin = Button::new("begin-change")
            .primary()
            .label("Create")
            .disabled(self.works)
            .on_click(cx.listener(|form, _, _, cx| form.begin(cx)));
        v_flex()
            .gap_4()
            .child(field("What should change?", "").child(Input::new(&self.title)))
            .child(field("Why, and what will be different?", hint).child(Textarea::new(&self.why)))
            .children(branch)
            .children(problem)
            .child(h_flex().justify_end().child(begin))
    }
}
