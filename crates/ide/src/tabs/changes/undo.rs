//! The question which files are undone.

use gpui_kit::{
    component::{checkbox::Checkbox, v_flex, ActiveTheme as _},
    *,
};
use rusty_app::changes::{ChangedFile, OpenChanges};

/// All files are chosen first, except those that someone else changed.
pub struct FilesToUndo(Vec<(ChangedFile, IsChosen)>);

type IsChosen = bool;

impl FilesToUndo {
    pub fn new(open: &OpenChanges) -> Self {
        let files = open.files.iter();
        Self(
            files
                .map(|file| (file.clone(), !file.changed_by_others))
                .collect(),
        )
    }

    /// The files that are left as they are. `None` when that is all of them.
    pub fn except(&self) -> Option<Vec<String>> {
        let except = self.0.iter().filter(|(_, is_chosen)| !is_chosen);
        let except: Vec<_> = except.map(|(file, _)| file.path.clone()).collect();
        (except.len() < self.0.len()).then_some(except)
    }
}

impl Render for FilesToUndo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let files = self.0.iter().enumerate().map(|(place, (file, is_chosen))| {
            let choose = cx.listener(move |files, is_chosen: &bool, _, cx| {
                files.0[place].1 = *is_chosen;
                cx.notify();
            });
            let warning =
                file.changed_by_others.then(|| {
                    div().pl_6().text_xs().text_color(cx.theme().warning).child(
                        "Someone else changed this file afterwards. Undoing loses that, too.",
                    )
                });
            v_flex()
                .child(
                    Checkbox::new(("undo-file", place))
                        .label(file.path.clone())
                        .checked(*is_chosen)
                        .on_change(choose),
                )
                .children(warning)
        });
        let files: Vec<_> = files.collect();
        v_flex()
            .gap_3()
            .child("These files become as they were before the agent worked. The agent is told.")
            .child(
                v_flex()
                    .id("files-to-undo")
                    .max_h(rems(18.))
                    .overflow_y_scroll()
                    .gap_2()
                    .children(files),
            )
    }
}
