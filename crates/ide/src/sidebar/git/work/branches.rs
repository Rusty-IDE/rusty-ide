//! The dialog with the branches of a repository.

use gpui_kit::{
    component::{
        button::{Button, ButtonVariants as _},
        h_flex,
        input::{Input, InputState},
        v_flex, ActiveTheme as _, Icon, IconName, Sizable as _, WindowExt as _,
    },
    TestSupportExt as _, *,
};
use rusty_app::git::{Branch, Order};

use crate::{name, theme};

use super::Work;

/// See the module.
struct Branches {
    work: Entity<Work>,
    /// Empty until Git has answered. The error is for the user.
    all: Result<Vec<Branch>, String>,
    /// Only branches with this text are shown.
    wanted: Entity<InputState>,
    _follows: Subscription,
}

/// What a button does with a branch.
type Act = fn(&mut Work, &Branch, &mut Window, &mut Context<Work>);

/// Opens it.
pub fn open(work: &Entity<Work>, window: &mut Window, cx: &mut App) {
    let work = work.clone();
    // The work itself opens this, so it cannot be read before that is done.
    window.defer(cx, move |window, cx| {
        let branches = cx.new(|cx| Branches::new(work, window, cx));
        window.open_dialog(cx, move |dialog, _, _| {
            dialog.title("Branches").w(px(480.)).child(branches.clone())
        });
    });
}

impl Branches {
    fn new(work: Entity<Work>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let wanted = cx.new(|cx| InputState::new(window, cx).placeholder("Find a branch"));
        wanted.update(cx, |wanted, cx| wanted.focus(window, cx));
        let (git, repository) = {
            let work = work.read(cx);
            (work.project.git().clone(), work.repository.clone())
        };
        cx.spawn(async move |dialog, cx| {
            let all = git.branches(&repository).await;
            dialog.update(cx, |dialog, cx| {
                dialog.all = all;
                cx.notify();
            })
        })
        .detach_and_log_err(cx);
        Self {
            _follows: cx.observe(&wanted, |_, _, cx| cx.notify()),
            work,
            all: Ok(Vec::new()),
            wanted,
        }
    }

    fn typed(&self, cx: &App) -> String {
        self.wanted.read(cx).value().trim().to_owned()
    }

    /// Asks for the name of a new one. What the user was looking for is a good guess.
    fn create(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let work = self.work.clone();
        let question = name::Question {
            title: format!("New branch from {}", work.read(cx).head()),
            name: self.typed(cx),
            yes: "Create",
        };
        window.close_dialog(cx);
        let main = window.window_handle();
        let create = move |name: &str, cx: &mut App| {
            if name.trim().is_empty() {
                return Err("A branch needs a name.".into());
            }
            let order = Order::Create(name.trim().into());
            let work = work.clone();
            // The window is busy with the dialog.
            cx.defer(move |cx| {
                let given = main.update(cx, |_, window, cx| {
                    work.update(cx, |work, cx| work.give("Creating…", order, window, cx));
                });
                // Without a window there is nobody who wants it.
                drop(given);
            });
            Ok(())
        };
        name::ask(question, create, window, cx);
    }

    fn draw_branches(&self, cx: &App) -> Vec<AnyElement> {
        let all = match &self.all {
            Ok(all) => all,
            Err(why) => return vec![div().text_sm().child(why.clone()).into_any_element()],
        };
        let wanted = self.typed(cx).to_lowercase();
        let head = self.work.read(cx).head().to_owned();
        let shown = all
            .iter()
            .filter(|branch| branch.name.to_lowercase().contains(&wanted));
        shown
            .map(|branch| self.draw_branch(branch, &head, cx).into_any_element())
            .collect()
    }

    fn draw_branch(&self, branch: &Branch, head: &str, cx: &App) -> impl IntoElement {
        let name = SharedString::from(branch.name.clone());
        let is_current = branch.is_here && branch.name == head;
        let theme = cx.theme();
        let (hover, quiet) = (theme.accent, theme.muted_foreground);
        let line = h_flex()
            .id(SharedString::from(format!("branch {name}")))
            .test_support()
            .role(Role::Button)
            .aria_label(name.clone())
            .aria_selected(is_current)
            .flex_none()
            .h_8()
            .px_2()
            .gap_1()
            .text_sm()
            .rounded(theme.radius)
            .child(div().flex_1().min_w_0().truncate().child(name));
        if is_current {
            let here = div().text_xs().text_color(quiet).child("You are here");
            return line.child(here);
        }
        let switch = self.when_clicked(branch, |work, branch, window, cx| {
            work.change_files("Switching…", Order::Switch(branch.clone()), window, cx);
        });
        line.cursor_pointer()
            .hover(|line| line.bg(hover))
            .on_click(switch)
            .children(self.draw_buttons(branch, head))
    }

    fn draw_buttons(&self, branch: &Branch, head: &str) -> Vec<Button> {
        let name = &branch.name;
        let button = |what: &str, hint: String, icon: Icon| {
            Button::new(SharedString::from(format!("{what} {name}")))
                .ghost()
                .xsmall()
                .icon(icon)
                .tooltip(hint)
        };
        let merge = branch.has_more.then(|| {
            let hint = format!("Merge it into {head}");
            let act: Act = |work, branch, window, cx| {
                let merge = Order::Merge(branch.name.clone());
                work.change_files("Merging…", merge, window, cx);
            };
            button("merge", hint, theme::merge_icon()).on_click(self.when_clicked(branch, act))
        });
        let rebase = branch.has_more.then(|| {
            let hint = format!("Rebase {head} onto it…");
            let act: Act = |work, branch, window, cx| work.rebase(&branch.name, window, cx);
            button("rebase", hint, theme::rebase_icon()).on_click(self.when_clicked(branch, act))
        });
        // Those of the other side belong to everyone.
        let delete = branch.is_here.then(|| {
            let act: Act = |work, branch, window, cx| {
                work.delete_branch(branch.clone(), window, cx);
            };
            button("delete", "Delete it…".into(), theme::trash_icon())
                .on_click(self.when_clicked(branch, act))
        });
        [merge, rebase, delete].into_iter().flatten().collect()
    }

    /// Closes the dialog, and does this.
    fn when_clicked(
        &self,
        branch: &Branch,
        act: Act,
    ) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
        let (work, branch) = (self.work.clone(), branch.clone());
        move |_, window, cx| {
            // The line is not clicked as well.
            cx.stop_propagation();
            window.close_dialog(cx);
            work.update(cx, |work, cx| act(work, &branch, window, cx));
        }
    }
}

impl Render for Branches {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let create = Button::new("new-branch")
            .icon(IconName::Plus)
            .label("New branch…")
            .on_click(cx.listener(|dialog, _, window, cx| dialog.create(window, cx)));
        let hint = "What you have not committed stays with its branch, and is back when you are.";
        let top = h_flex()
            .gap_2()
            .child(div().flex_1().child(Input::new(&self.wanted)))
            .child(create);
        let list = v_flex()
            .id("all-branches")
            .h(rems(20.))
            .overflow_y_scroll()
            .children(self.draw_branches(cx));
        let hint = div()
            .text_xs()
            .text_color(cx.theme().muted_foreground)
            .child(hint);
        v_flex().gap_3().child(top).child(list).child(hint)
    }
}
