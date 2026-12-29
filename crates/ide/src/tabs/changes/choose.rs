//! The question which files are undone, or which drafts are written over what someone else changed.

use gpui_kit::{
    component::{checkbox::Checkbox, v_flex, ActiveTheme as _},
    *,
};
use rusty_app::changes::{ChangedFile, OpenChanges};

/// All files are chosen first, except those that someone else changed.
pub struct ChosenFiles {
    files: Vec<(ChangedFile, IsChosen)>,
    texts: Texts,
}

/// What the question says.
#[derive(Clone, Copy)]
pub struct Texts {
    pub title: &'static str,
    pub about: &'static str,
    /// What is lost in a file that someone else changed.
    pub warning: &'static str,
    pub yes: &'static str,
}

type IsChosen = bool;

impl ChosenFiles {
    pub fn new(open: &OpenChanges, texts: Texts) -> Self {
        let files = open.files.iter();
        let files = files.map(|file| (file.clone(), !file.changed_by_others));
        Self {
            files: files.collect(),
            texts,
        }
    }

    /// The files that are left as they are. `None` when that is all of them.
    pub fn except(&self) -> Option<Vec<String>> {
        let except = self.files.iter().filter(|(_, is_chosen)| !is_chosen);
        let except: Vec<_> = except.map(|(file, _)| file.path.clone()).collect();
        (except.len() < self.files.len()).then_some(except)
    }
}

impl Render for ChosenFiles {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let lost = self.texts.warning;
        let files = self
            .files
            .iter()
            .enumerate()
            .map(|(place, (file, is_chosen))| {
                let choose = cx.listener(move |files, is_chosen: &bool, _, cx| {
                    files.files[place].1 = *is_chosen;
                    cx.notify();
                });
                let warning = file.changed_by_others.then(|| {
                    div()
                        .pl_6()
                        .text_xs()
                        .text_color(cx.theme().warning)
                        .child(lost)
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
        v_flex().gap_3().child(self.texts.about).child(
            v_flex()
                .id("files-to-undo")
                .max_h(rems(18.))
                .overflow_y_scroll()
                .gap_2()
                .children(files),
        )
    }
}
