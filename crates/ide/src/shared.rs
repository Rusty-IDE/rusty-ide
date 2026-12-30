//! What several parts of the window need.

use std::{path::Path, sync::Arc};

use gpui_kit::{
    component::{v_flex, ActiveTheme as _},
    *,
};
use rusty_app::{settings::Settings, state::AppState, RustyApp};
use tokio::sync::watch;

/// The app, and what every part of the window can show of it. Cheap to share.
#[derive(Clone)]
pub struct Shared {
    pub app: Arc<RustyApp>,
    /// What the user chose. Change it with [`Shared::change_settings`].
    pub settings: Entity<Settings>,
    /// What is selected now. Change it with `app.state`.
    pub state: Entity<AppState>,
    /// What went wrong and the user has not put away yet.
    pub problems: Entity<Vec<String>>,
}

impl Shared {
    pub fn new(app: RustyApp, cx: &mut App) -> Self {
        Self {
            settings: follow(app.settings.changes(), cx),
            state: follow(app.state.changes(), cx),
            problems: cx.new(|_| app.problems.clone()),
            app: Arc::new(app),
        }
    }

    /// Changes an option. Everything that shows it follows.
    pub fn change_settings(&self, edit: impl FnOnce(&mut Settings), cx: &mut App) {
        if let Err(why) = self.app.settings.change(Box::new(edit)) {
            self.tell(why, cx);
        }
    }

    /// Shows the user that something went wrong.
    pub fn tell(&self, problem: String, cx: &mut App) {
        self.problems.update(cx, |problems, cx| {
            problems.push(problem);
            cx.notify();
        });
    }
}

/// Something of the app that the window can observe. It is always what the app says.
pub fn follow<T: Clone + 'static>(mut changes: watch::Receiver<T>, cx: &mut App) -> Entity<T> {
    let now = changes.borrow_and_update().clone();
    cx.new(|cx| {
        let follows = cx.spawn(async move |shown: WeakEntity<T>, cx| {
            while changes.changed().await.is_ok() {
                let now = changes.borrow_and_update().clone();
                let updated = shown.update(cx, |shown, cx| {
                    *shown = now;
                    cx.notify();
                });
                if updated.is_err() {
                    return;
                }
            }
        });
        follows.detach();
        now
    })
}

/// A small heading above a list, like in the first Rusty.
pub fn heading(text: impl Into<SharedString>, cx: &App) -> Div {
    let text: SharedString = text.into();
    quiet(cx)
        .font_weight(FontWeight::BOLD)
        .child(text.to_uppercase())
}

/// The same above what is in a folder. Its name stays as it is.
pub fn folder_heading(folder: impl Into<SharedString>, cx: &App) -> Div {
    quiet(cx).child(folder.into())
}

fn quiet(cx: &App) -> Div {
    div()
        .font_family(cx.theme().mono_font_family.clone())
        .text_xs()
        .text_color(cx.theme().muted_foreground)
}

/// The last part of a path.
pub fn name_of(path: &Path) -> String {
    let name = path.file_name().unwrap_or(path.as_os_str());
    name.to_string_lossy().into_owned()
}

/// Where something is, as seen from the project. The project itself has its name, and what is outside its whole path.
pub fn path_in(project: &Path, path: &Path) -> String {
    match path.strip_prefix(project) {
        Ok(inside) if inside.as_os_str().is_empty() => name_of(path),
        Ok(inside) => inside.display().to_string(),
        Err(_) => path.display().to_string(),
    }
}

/// A label above a field in a dialog, with a hint when it is not empty.
pub fn field(label: &'static str, hint: &str) -> Div {
    let hint = (!hint.is_empty()).then(|| div().text_xs().opacity(0.7).child(hint.to_owned()));
    v_flex()
        .gap_1()
        .child(div().text_sm().child(label))
        .children(hint)
}
