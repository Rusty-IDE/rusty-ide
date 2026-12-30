//! Names with secret values that the user enters, each in a line: the headers of a provider, or the variables of a program.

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
pub struct SecretLines {
    /// What a line is for, such as `header`.
    what: &'static str,
    lines: Vec<Line>,
}

struct Line {
    name: Entity<InputState>,
    /// Empty when the saved value stays.
    value: Entity<InputState>,
    /// The name it was saved with.
    saved: Option<String>,
}

/// The names of all lines, and the new values by their names.
type Described = (Vec<String>, Vec<(String, String)>);

impl SecretLines {
    pub fn new(
        what: &'static str,
        names: &[String],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let lines = names.iter().map(|name| Line::new(Some(name), window, cx));
        Self {
            what,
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
                return Err(format!("The {} “{name}” has no value.", self.what));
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

impl Render for SecretLines {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let add = Button::new("add-line")
            .small()
            .icon(IconName::Plus)
            .label(format!("Add a {}", self.what))
            .on_click(cx.listener(|lines, _, window, cx| {
                lines.lines.push(Line::new(None, window, cx));
                cx.notify();
            }));
        let lines = self.lines.iter().enumerate().map(|(place, line)| {
            let remove = Button::new(("remove-line", place))
                .ghost()
                .small()
                .icon(IconName::Close)
                .tooltip(format!("Remove this {}", self.what))
                .on_click(cx.listener(move |lines, _, _, cx| {
                    lines.lines.remove(place);
                    cx.notify();
                }));
            let name = Input::new(&line.name).id(("line-name", place));
            let value = Input::new(&line.value).id(("line-value", place));
            h_flex()
                .gap_2()
                .child(div().flex_1().child(name))
                .child(div().flex_1().child(value))
                .child(remove)
        });
        v_flex().gap_2().children(lines).child(h_flex().child(add))
    }
}
