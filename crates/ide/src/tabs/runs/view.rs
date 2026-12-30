//! Draws the tab.

use gpui_kit::{
    component::{
        alert::Alert,
        h_flex,
        tab::{Tab, TabBar},
        v_flex, ActiveTheme as _, ElementExt as _,
    },
    *,
};

use super::{Page, RunsTab};

/// From this width on, the details of a step are beside the steps, and otherwise below them.
const WIDE: Pixels = px(760.);

const PAGES: [(Page, &str); 2] = [(Page::Runs, "Runs"), (Page::Tokens, "Tokens")];

impl RunsTab {
    fn draw_top(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let shown = PAGES.iter().position(|(page, _)| *page == self.page);
        let pages = TabBar::new("runs-pages")
            .underline()
            .selected_index(shown.unwrap_or_default())
            .children(PAGES.map(|(_, name)| Tab::new().label(name)))
            .on_click(cx.listener(|tab, place: &usize, _, cx| {
                tab.page = PAGES[*place].0;
                cx.notify();
            }));
        h_flex().flex_none().px_3().pt_2().child(pages)
    }

    /// Notices how much space there is.
    fn measure(tab: Entity<Self>) -> impl Fn(Bounds<Pixels>, &mut Window, &mut App) + 'static {
        move |bounds, window, cx| {
            let is_wide = bounds.size.width >= WIDE;
            if tab.read(cx).is_wide != is_wide {
                tab.update(cx, |tab, _| tab.is_wide = is_wide);
                // Nothing can be drawn again while it is drawn.
                let tab = tab.clone();
                window.on_next_frame(move |_, cx| tab.update(cx, |_, cx| cx.notify()));
            }
        }
    }
}

impl Render for RunsTab {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = match (self.page, self.run()) {
            (Page::Tokens, _) => self.draw_tokens(cx).into_any_element(),
            (Page::Runs, Some(run)) => self.draw_run(run, cx).into_any_element(),
            (Page::Runs, None) => self.draw_list(cx).into_any_element(),
        };
        let problem = self.problem.clone();
        let problem = problem.map(|why| div().p_3().child(Alert::error("runs-problem", why)));
        v_flex()
            .on_prepaint(Self::measure(cx.entity()))
            .size_full()
            .bg(cx.theme().background)
            .child(self.draw_top(cx))
            .children(problem)
            .child(div().flex_1().min_h_0().child(body))
    }
}
