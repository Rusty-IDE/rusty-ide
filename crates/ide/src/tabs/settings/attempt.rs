//! A button that does something, with what came of it below.

use std::{future::Future, pin::Pin, rc::Rc};

use gpui_kit::{
    component::{button::Button, v_flex, Sizable as _},
    TestSupportExt as _, *,
};

use crate::rows::quiet;

/// See the module.
pub struct Attempt {
    id: &'static str,
    label: &'static str,
    does: Rc<dyn Fn() -> Doing>,
    result: Option<SharedString>,
}

/// It ends with what the user should know.
type Doing = Pin<Box<dyn Future<Output = String>>>;

impl Attempt {
    pub fn new<D: Future<Output = String> + 'static>(
        id: &'static str,
        label: &'static str,
        does: impl Fn() -> D + 'static,
    ) -> Self {
        Self {
            id,
            label,
            does: Rc::new(move || Box::pin(does())),
            result: None,
        }
    }

    fn start(&self, cx: &mut Context<Self>) {
        let doing = (self.does)();
        cx.spawn(async move |part, cx| {
            let result = doing.await;
            let shown = part.update(cx, |part, cx| {
                part.result = Some(result.into());
                cx.notify();
            });
            // The tab may be closed already.
            drop(shown);
        })
        .detach();
    }
}

impl Render for Attempt {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let result = self.result.clone().map(|result| {
            let id = SharedString::from(format!("{}-result", self.id));
            quiet(result, cx).id(id).test_support()
        });
        let button = Button::new(self.id)
            .small()
            .label(self.label)
            .on_click(cx.listener(|part, _, _, cx| part.start(cx)));
        v_flex()
            .items_start()
            .gap_2()
            .child(button)
            .children(result)
    }
}
