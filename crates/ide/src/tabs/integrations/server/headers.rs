//! The headers that a provider wants besides the key, each in a line.

use gpui_kit::{
    component::{
        button::{Button, ButtonVariants as _},
        h_flex,
        input::{Input, InputState},
        v_flex, IconName, Sizable as _,
    },
    *,
};

/// See the module.
pub struct Headers {
    lines: Vec<Line>,
}

struct Line {
    name: Entity<InputState>,
    /// Empty when the saved value stays.
    value: Entity<InputState>,
    /// The name it was saved with.
    saved: Option<String>,
}

/// The names of all headers, and the new values by their names.
type Described = (Vec<String>, Vec<(String, String)>);

impl Headers {
    pub fn new(names: &[String], window: &mut Window, cx: &mut Context<Self>) -> Self {
        let lines = names.iter().map(|name| Line::new(Some(name), window, cx));
        Self {
            lines: lines.collect(),
        }
    }

    /// Lines that are empty do not count.
    pub fn described(&self, cx: &App) -> Result<Described, String> {
        let (mut names, mut values) = (Vec::new(), Vec::new());
        for line in &self.lines {
            let text = |field: &Entity<InputState>| field.read(cx).value().trim().to_owned();
            let (name, value) = (text(&line.name), text(&line.value));
            if name.is_empty() && value.is_empty() {
                continue;
            }
            if !value.is_empty() {
                values.push((name.clone(), value));
            } else if line.saved.as_ref() != Some(&name) {
                return Err(format!("The header “{name}” has no value."));
            }
            names.push(name);
        }
        Ok((names, values))
    }
}

impl Line {
    fn new(saved: Option<&String>, window: &mut Window, cx: &mut App) -> Self {
        let (name, saved) = (saved.cloned().unwrap_or_default(), saved.cloned());
        let hint = saved.as_ref().map_or("Value", |_| "Saved");
        Self {
            name: cx.new(|cx| {
                let field = InputState::new(window, cx).placeholder("Name");
                field.default_value(name)
            }),
            value: cx.new(|cx| {
                let field = InputState::new(window, cx).placeholder(hint);
                field.masked(true)
            }),
            saved,
        }
    }
}

impl Render for Headers {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let add = Button::new("add-header")
            .small()
            .icon(IconName::Plus)
            .label("Add a header")
            .on_click(cx.listener(|headers, _, window, cx| {
                headers.lines.push(Line::new(None, window, cx));
                cx.notify();
            }));
        let lines = self.lines.iter().enumerate().map(|(place, line)| {
            let remove = Button::new(("remove-header", place))
                .ghost()
                .small()
                .icon(IconName::Close)
                .tooltip("Remove this header")
                .on_click(cx.listener(move |headers, _, _, cx| {
                    headers.lines.remove(place);
                    cx.notify();
                }));
            let name = Input::new(&line.name).id(("header-name", place));
            let value = Input::new(&line.value).id(("header-value", place));
            h_flex()
                .gap_2()
                .child(div().flex_1().child(name))
                .child(div().flex_1().child(value))
                .child(remove)
        });
        v_flex().gap_2().children(lines).child(h_flex().child(add))
    }
}
