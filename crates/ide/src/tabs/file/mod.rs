//! A file, to read it.
//!
//! The file is read again whenever the tab comes to the front, because the agent may have changed it. Nothing can be written
//! here yet.

mod tab;
mod view;

use std::{path::PathBuf, sync::Arc};

use gpui_kit::{component::input::EditorState, *};
use rusty_app::files::Files;

/// See the module.
pub struct FileTab {
    path: PathBuf,
    files: Arc<dyn Files>,
    text: Entity<EditorState>,
    /// Why there is no text.
    problem: Option<String>,
    /// Reads the file. A new one ends the old one.
    reads: Task<()>,
}

impl FileTab {
    pub fn new(
        path: PathBuf,
        files: Arc<dyn Files>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let extension = path.extension().unwrap_or(path.as_os_str());
        let language = extension.to_string_lossy().into_owned();
        let text = cx.new(|cx| {
            EditorState::new(window, cx)
                .language(language)
                .line_number(true)
        });
        Self {
            path,
            files,
            text,
            problem: None,
            reads: Task::ready(()),
        }
    }

    fn read_again(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (files, path) = (self.files.clone(), self.path.clone());
        self.reads = cx.spawn_in(window, async move |tab, cx| {
            let read = files.read(path).await;
            let told = tab.update_in(cx, |tab, window, cx| tab.show(read, window, cx));
            // Without the tab nobody wants to know.
            drop(told);
        });
    }

    fn show(&mut self, read: Result<String, String>, window: &mut Window, cx: &mut Context<Self>) {
        cx.notify();
        match read {
            Ok(text) => {
                self.problem = None;
                // Setting the same text again would scroll to the beginning.
                if self.text.read(cx).value() != text {
                    self.text
                        .update(cx, |field, cx| field.set_value(text, window, cx));
                }
            }
            Err(why) => self.problem = Some(why),
        }
    }

    fn copy_path(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        let path = self.path.display().to_string();
        cx.write_to_clipboard(ClipboardItem::new_string(path));
    }
}
