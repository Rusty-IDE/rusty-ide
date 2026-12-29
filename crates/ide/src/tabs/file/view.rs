//! Draws a file.

use gpui_kit::{
    component::{alert::Alert, input::Editor, ActiveTheme as _},
    *,
};

use super::FileTab;

impl Render for FileTab {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = match &self.problem {
            Some(why) => div()
                .p_4()
                .child(Alert::error("not-read", why.clone()))
                .into_any_element(),
            None => Editor::new(&self.text)
                .readonly(true)
                .bordered(false)
                .size_full()
                .into_any_element(),
        };
        div().size_full().bg(cx.theme().background).child(body)
    }
}
