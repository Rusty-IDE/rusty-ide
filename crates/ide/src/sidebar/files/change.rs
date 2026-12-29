//! Makes, renames and deletes files and folders.

use std::{
    future::Future,
    path::{Path, PathBuf},
};

use gpui_kit::{component::WindowExt as _, *};
use rusty_app::files::{place_of, Kind};

use crate::{
    name::{self, Question},
    shared::name_of,
    sidebar::OpenTab,
    tabs::What,
};

use super::FileTree;

/// The user moved a file or folder, or deleted it.
pub struct Moved {
    pub from: PathBuf,
    /// Where it is now, unless it is in the trash.
    pub to: Option<PathBuf>,
}

impl EventEmitter<Moved> for FileTree {}

impl FileTree {
    pub(super) fn new_at_top(&mut self, kind: Kind, window: &mut Window, cx: &mut Context<Self>) {
        let folder = self.project.folder().to_owned();
        Self::want_new(kind, folder, window, cx);
    }

    pub(super) fn want_new(
        kind: Kind,
        folder: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let what = match kind {
            Kind::File => "file",
            Kind::Folder => "folder",
        };
        let question = Question {
            title: format!("New {what} in {}", name_of(&folder)),
            name: String::new(),
            yes: "Create",
        };
        ask(
            question,
            folder,
            move |files, path, cx| files.create(path, kind, cx),
            window,
            cx,
        );
    }

    pub(super) fn want_to_rename(from: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let name = name_of(&from);
        let question = Question {
            title: format!("Rename {name}"),
            name,
            yes: "Rename",
        };
        let folder = from.parent().unwrap_or(&from).into();
        ask(
            question,
            folder,
            move |files, to, cx| files.rename(from.clone(), to, cx),
            window,
            cx,
        );
    }

    pub(super) fn want_to_delete(path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let files = cx.entity();
        window.open_alert_dialog(cx, move |dialog, _, _| {
            let (files, path) = (files.clone(), path.clone());
            dialog
                .confirm()
                .title(format!("Delete {}?", name_of(&path)))
                .description("It goes to the Trash, where you can get it back.")
                .ok_text("Delete")
                .on_ok(move |_, _, cx| {
                    files.update(cx, |files, cx| files.delete(path.clone(), cx));
                    true
                })
        });
    }

    fn create(&self, path: PathBuf, kind: Kind, cx: &mut Context<Self>) {
        let files = self.project.files().clone();
        let made = path.clone();
        let work = async move { files.create(made, kind).await };
        self.work(work, cx, move |files, cx| {
            files.open_around(&path);
            if kind == Kind::File {
                cx.emit(OpenTab(What::File(path)));
            }
        });
    }

    fn rename(&self, from: PathBuf, to: PathBuf, cx: &mut Context<Self>) {
        if from == to {
            return;
        }
        let files = self.project.files().clone();
        let documents = self.shared.app.documents.clone();
        let moved = Moved {
            from: from.clone(),
            to: Some(to.clone()),
        };
        let work = async move {
            documents.settle(&from).await?;
            files.rename(from, to).await
        };
        self.work(work, cx, |_, cx| cx.emit(moved));
    }

    fn delete(&self, path: PathBuf, cx: &mut Context<Self>) {
        let files = self.project.files().clone();
        let documents = self.shared.app.documents.clone();
        let moved = Moved {
            from: path.clone(),
            to: None,
        };
        let work = async move {
            documents.settle(&path).await?;
            files.trash(path).await
        };
        self.work(work, cx, |_, cx| cx.emit(moved));
    }

    /// Shows what came of the work. When it worked, `then` follows.
    fn work(
        &self,
        work: impl Future<Output = Result<(), String>> + 'static,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, &mut Context<Self>) + 'static,
    ) {
        cx.spawn(async move |files, cx| {
            let done = work.await;
            files.update(cx, |files, cx| {
                match done {
                    Ok(()) => then(files, cx),
                    Err(why) => files.shared.tell(why, cx),
                }
                files.read_all(cx);
            })
        })
        .detach_and_log_err(cx);
    }

    /// Opens the folders down to this.
    fn open_around(&mut self, path: &Path) {
        let project = self.project.folder().to_owned();
        let folders = path.ancestors().skip(1);
        let folders = folders.take_while(|folder| *folder != project);
        self.open.extend(folders.map(Path::to_owned));
    }
}

/// Asks for a name, and does it with its place.
fn ask(
    question: Question,
    folder: PathBuf,
    then: impl Fn(&FileTree, PathBuf, &mut Context<FileTree>) + 'static,
    window: &mut Window,
    cx: &mut Context<FileTree>,
) {
    let files = cx.entity();
    let then = move |typed: &str, cx: &mut App| {
        let place = place_of(&folder, typed)?;
        files.update(cx, |files, cx| then(files, place, cx));
        Ok(())
    };
    name::ask(question, then, window, cx);
}
