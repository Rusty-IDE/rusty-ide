//! The question for a name.

use gpui_kit::{
    component::{
        input::{Input, InputState},
        v_flex, ActiveTheme as _,
    },
    *,
};

/// The field, and why the name does not work.
pub struct Name {
    field: Entity<InputState>,
    problem: Option<String>,
}

impl Name {
    /// The user can type at once.
    pub fn new(name: &str, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let name = name.to_owned();
        let field = cx.new(|cx| InputState::new(window, cx).default_value(name));
        field.update(cx, |field, cx| field.focus(window, cx));
        Self {
            field,
            problem: None,
        }
    }

    pub fn typed(&self, cx: &App) -> String {
        self.field.read(cx).value().to_string()
    }

    pub fn tell(&mut self, problem: String, cx: &mut Context<Self>) {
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
