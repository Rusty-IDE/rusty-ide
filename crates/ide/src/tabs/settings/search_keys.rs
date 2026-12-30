//! The keys of the services that search the web.

use gpui_kit::{
    component::{
        alert::Alert,
        button::{Button, ButtonVariants as _},
        h_flex,
        input::{Input, InputContentType, InputEvent, InputState},
        v_flex, Sizable as _,
    },
    *,
};
use rusty_app::web_search::{Service, SERVICES};

use crate::{rows::quiet, shared::Shared};

/// See the module.
pub struct SearchKeysPart {
    shared: Shared,
    lines: Vec<Line>,
    problem: Option<String>,
}

struct Line {
    service: Service,
    field: Entity<InputState>,
    /// Whether a key is saved. `None` until that is known.
    has_key: Option<bool>,
    _follows: Subscription,
}

/// What the user wants with a key.
enum Wish {
    Look,
    Save(String),
    Forget,
}

impl SearchKeysPart {
    pub fn new(shared: Shared, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let lines = SERVICES.into_iter().enumerate();
        let lines = lines.map(|(place, service)| {
            let field = cx.new(|cx| {
                InputState::new(window, cx)
                    .masked(true)
                    .placeholder("API key")
            });
            Line {
                service,
                _follows: cx.subscribe_in(&field, window, move |part, _, event, window, cx| {
                    if matches!(event, InputEvent::PressEnter { .. }) {
                        part.save(place, window, cx);
                    }
                }),
                field,
                has_key: None,
            }
        });
        let part = Self {
            shared,
            lines: lines.collect(),
            problem: None,
        };
        for place in 0..part.lines.len() {
            part.work(place, Wish::Look, cx);
        }
        part
    }

    fn save(&self, place: usize, window: &mut Window, cx: &mut Context<Self>) {
        let field = &self.lines[place].field;
        let key = field.read(cx).value().trim().to_owned();
        if key.is_empty() {
            return;
        }
        field.update(cx, |field, cx| field.set_value("", window, cx));
        self.work(place, Wish::Save(key), cx);
    }

    fn work(&self, place: usize, wish: Wish, cx: &mut Context<Self>) {
        let (keys, service) = (
            self.shared.app.search_keys.clone(),
            self.lines[place].service,
        );
        cx.spawn(async move |part, cx| {
            let done = match wish {
                Wish::Look => Ok(()),
                Wish::Save(key) => keys.save(service, key).await,
                Wish::Forget => keys.forget(service).await,
            };
            let has_key = match done {
                Ok(()) => keys.is_there(service).await,
                Err(why) => Err(why),
            };
            let shown = part.update(cx, |part, cx| {
                part.problem = has_key.as_ref().err().cloned();
                part.lines[place].has_key = has_key.ok();
                cx.notify();
            });
            // The tab may be closed already.
            drop(shown);
        })
        .detach();
    }

    fn draw_line(&self, place: usize, line: &Line, cx: &mut Context<Self>) -> Div {
        let Service { label, page, .. } = line.service;
        let state = match line.has_key {
            None => "",
            Some(true) => "A key is saved",
            Some(false) => "No key",
        };
        let forget = (line.has_key == Some(true)).then(|| {
            Button::new(("forget-search-key", place))
                .ghost()
                .small()
                .label("Remove")
                .on_click(cx.listener(move |part, _, _, cx| part.work(place, Wish::Forget, cx)))
        });
        let get = Button::new(("get-search-key", place))
            .link()
            .small()
            .label("Get a key")
            .on_click(move |_, _, cx| cx.open_url(page));
        let save = Button::new(("save-search-key", place))
            .small()
            .label("Save")
            .on_click(cx.listener(move |part, _, window, cx| part.save(place, window, cx)));
        let field = Input::new(&line.field)
            .id(("search-key", place))
            .small()
            .content_type(InputContentType::Password)
            .aria_label(format!("API key for {label}"));
        h_flex()
            .gap_2()
            .text_sm()
            .child(div().w(rems(5.)).child(label))
            .child(quiet(state, cx).w(rems(8.)))
            .child(div().flex_1().min_w_0().child(field))
            .child(save)
            .children(forget)
            .child(get)
    }
}

impl Render for SearchKeysPart {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let lines = self.lines.iter().enumerate();
        let lines: Vec<_> = lines
            .map(|(place, line)| self.draw_line(place, line, cx))
            .collect();
        let problem = self.problem.clone();
        let problem = problem.map(|why| Alert::warning("search-key-problem", why));
        v_flex().gap_2().children(lines).children(problem)
    }
}
