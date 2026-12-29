//! The question for a name, such as that of a new file.

use std::rc::Rc;

use gpui_kit::{
    component::{
        input::{Input, InputState},
        v_flex, ActiveTheme as _, WindowExt as _,
    },
    *,
};

/// What to ask.
pub struct Question {
    pub title: String,
    /// The name that is there at first.
    pub name: String,
    pub yes: &'static str,
}

/// Asks in a dialog, until `then` takes the name. Its error is for the user.
pub fn ask(
    question: Question,
    then: impl Fn(&str, &mut App) -> Result<(), String> + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    let (question, then) = (Rc::new(question), Rc::new(then));
    let name = cx.new(|cx| Name::new(&question.name, window, cx));
    window.open_alert_dialog(cx, move |dialog, _, _| {
        let (then, name) = (then.clone(), name.clone());
        dialog
            .confirm()
            .title(question.title.clone())
            .description(name.clone())
            .ok_text(question.yes)
            .on_ok(move |_, _, cx| {
                let typed = name.read(cx).typed(cx);
                match then(&typed, cx) {
                    Ok(()) => true,
                    Err(why) => {
                        name.update(cx, |name, cx| name.tell(why, cx));
                        false
                    }
                }
            })
    });
}

/// The field, and why the name does not work.
struct Name {
    field: Entity<InputState>,
    problem: Option<String>,
}

impl Name {
    /// The user can type at once.
    fn new(name: &str, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let name = name.to_owned();
        let field = cx.new(|cx| InputState::new(window, cx).default_value(name));
        field.update(cx, |field, cx| field.focus(window, cx));
        Self {
            field,
            problem: None,
        }
    }

    fn typed(&self, cx: &App) -> String {
        self.field.read(cx).value().to_string()
    }

    fn tell(&mut self, problem: String, cx: &mut Context<Self>) {
        self.problem = Some(problem);
        cx.notify();
    }
}

impl Render for Name {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let danger = cx.theme().danger;
        let problem = self.problem.clone();
        let problem = problem.map(|why| div().text_sm().text_color(danger).child(why));
        v_flex()
            .gap_2()
            .child(Input::new(&self.field))
            .children(problem)
    }
}
