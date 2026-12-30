//! Shows the work in the background: in the bar at the bottom, and as a list when the user clicks there.

use gpui_kit::{
    component::{
        button::{Button, ButtonVariants as _},
        h_flex,
        popover::Popover,
        status_bar::StatusBar,
        v_flex, ActiveTheme as _, Sizable as _,
    },
    *,
};
use rusty_app::processes::{Processes, Shown, State};

use crate::shared::heading;

use super::MainWindow;

impl MainWindow {
    /// The bar at the bottom: the work in the background, and the folder.
    pub(super) fn draw_status(&self, cx: &App) -> StatusBar {
        let open = self.open.as_ref();
        let folder = open.map(|open| open.project.folder().display().to_string());
        StatusBar::new()
            .left(self.draw_processes(cx))
            .right(folder.unwrap_or_default())
    }

    fn draw_processes(&self, cx: &App) -> impl IntoElement {
        let all = self.processes.read(cx).clone();
        let working = all.iter().filter(|one| one.state == State::Working);
        let working: Vec<_> = working.map(|one| one.name.clone()).collect();
        let failed = all.iter().any(|one| matches!(one.state, State::Failed(_)));
        let label = match (working.is_empty(), failed) {
            (false, _) => format!("Working: {}", working.join(", ")),
            (true, true) => "Something failed".into(),
            (true, false) => "Ready".into(),
        };
        let button = Button::new("processes")
            .ghost()
            .xsmall()
            .loading(!working.is_empty())
            .label(label);
        let processes = self.shared.app.processes.clone();
        Popover::new("process-list")
            .anchor(Anchor::BottomLeft)
            .trigger(button)
            .content(move |_, _, cx| {
                let lines = all.iter().map(|one| draw_line(one, &processes, cx));
                v_flex()
                    .w(rems(26.))
                    .gap_2()
                    .child(heading("In the background", cx))
                    .children(lines.collect::<Vec<_>>())
            })
    }
}

fn draw_line(one: &Shown, processes: &Processes, cx: &App) -> AnyElement {
    let (name, theme) = (SharedString::from(&one.name), cx.theme());
    let (state, color) = match &one.state {
        State::Working => ("working".into(), theme.primary),
        State::Waiting => ("waiting".into(), theme.muted_foreground),
        State::Done => ("done".into(), theme.success),
        State::Stopped => ("stopped".into(), theme.muted_foreground),
        State::Failed(why) => (why.clone(), theme.danger),
    };
    let processes = processes.clone();
    let button = Button::new(name.clone()).ghost().xsmall();
    let wanted = one.name.clone();
    let button = if one.state.goes_on() {
        button
            .label("Stop")
            .on_click(move |_, _, _| processes.stop(&wanted))
    } else {
        button
            .label("Again")
            .on_click(move |_, _, _| processes.again(&wanted))
    };
    // A word like "waiting" stays whole beside a long text. A long reason stands alone, and takes the next line.
    let facts = h_flex()
        .flex_wrap()
        .gap_x_2()
        .text_xs()
        .child(div().max_w_full().text_color(color).child(state))
        .child(
            div()
                .max_w_full()
                .text_color(theme.muted_foreground)
                .child(one.how_far.clone()),
        );
    h_flex()
        .gap_3()
        .text_sm()
        .child(v_flex().flex_1().min_w_0().child(name).child(facts))
        .child(button)
        .into_any_element()
}
