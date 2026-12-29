//! Files in the window.

use std::{fs, path::PathBuf, time::Duration};

use gpui_kit::{test::TestWindowExt as _, AnyWindowHandle, SharedString, TestAppContext};
use rusty_app::files::{Changed, Documents};
use tempfile::TempDir;

use crate::{Quit, Save};

use super::{
    click,
    made_up::{bench, open, settle},
    open_tabs,
};

/// Where the menu of a file has these.
const RENAME: usize = 3;
const DELETE: usize = 4;

struct Opened {
    window: AnyWindowHandle,
    documents: Documents,
    folder: TempDir,
}

/// Opens the file `a.rs`. Its tab has the number 3.
fn open_file(cx: &mut TestAppContext) -> Opened {
    let bench = bench();
    let documents = bench.app.documents.clone();
    let opened = Opened {
        window: open(bench.app, cx),
        documents,
        folder: bench.folder,
    };
    click(opened.line("a.rs"), opened.window, cx);
    assert_eq!(open_tabs(opened.window, cx), [2, 3]);
    opened
}

impl Opened {
    fn path(&self, name: &str) -> PathBuf {
        self.folder.path().join(name)
    }

    /// The line of a file in the tree.
    fn line(&self, name: &str) -> SharedString {
        self.path(name).display().to_string().into()
    }

    fn disk(&self) -> String {
        fs::read_to_string(self.path("a.rs")).unwrap()
    }

    fn others_write(&self, text: &str, cx: &TestAppContext) {
        fs::write(self.path("a.rs"), text).unwrap();
        self.documents.look(&Changed::Anything);
        settle(cx);
    }

    fn is_there(&self, id: &'static str, cx: &mut TestAppContext) -> bool {
        let found = self
            .window
            .update(cx, |_, window, _| window.try_find(id).is_some());
        found.unwrap()
    }

    /// Picks something in the menu of a file.
    fn pick(&self, name: &str, item: usize, cx: &mut TestAppContext) {
        let line = self.line(name);
        let clicked = self
            .window
            .update(cx, |_, window, cx| window.right_click(line, cx));
        clicked.unwrap();
        settle(cx);
        let picked = self.window.update(cx, |_, window, cx| {
            window.within("popup-menu").click(item, cx);
        });
        picked.unwrap();
        settle(cx);
    }
}

#[gpui_kit::test]
fn typing_is_saved_by_itself_and_at_once_with_the_key(cx: &mut TestAppContext) {
    let file = open_file(cx);
    cx.simulate_input(file.window, "// one ");
    assert_eq!(file.disk(), "fn main() {}");
    std::thread::sleep(Duration::from_millis(700));
    settle(cx);
    assert_eq!(file.disk(), "// one fn main() {}");
    cx.simulate_input(file.window, "two ");
    cx.dispatch_action(file.window, Save);
    settle(cx);
    assert_eq!(file.disk(), "// one two fn main() {}");
}

#[gpui_kit::test]
fn the_cursor_stays_when_someone_else_changes_other_lines(cx: &mut TestAppContext) {
    let file = open_file(cx);
    cx.simulate_input(file.window, "x");
    cx.dispatch_action(file.window, Save);
    settle(cx);
    file.others_write("first\nxfn main() {}", cx);
    cx.simulate_input(file.window, "y");
    cx.dispatch_action(file.window, Save);
    settle(cx);
    assert_eq!(file.disk(), "first\nxyfn main() {}");
}

#[gpui_kit::test]
fn the_user_decides_when_someone_else_changed_the_file_too(cx: &mut TestAppContext) {
    let file = open_file(cx);
    cx.simulate_input(file.window, "mine ");
    file.others_write("theirs", cx);
    assert!(file.is_there("keep-mine", cx));
    click(("close-tab", 3_usize), file.window, cx);
    assert_eq!(open_tabs(file.window, cx), [2, 3], "it asks first");
    click("cancel", file.window, cx);
    cx.dispatch_action(file.window, Quit);
    settle(cx);
    assert!(file.is_there("ok", cx), "it asks before quitting, too");
    click("cancel", file.window, cx);
    click("take-other", file.window, cx);
    assert!(!file.is_there("keep-mine", cx));
    assert_eq!(file.disk(), "theirs");
}

#[gpui_kit::test]
fn files_are_made_renamed_and_deleted_in_the_tree(cx: &mut TestAppContext) {
    let file = open_file(cx);
    let window = file.window;
    click("New file", window, cx);
    cx.simulate_input(window, "../out");
    click("ok", window, cx);
    assert!(file.is_there("ok", cx), "this is no name");
    click("cancel", window, cx);
    click("New file", window, cx);
    cx.simulate_input(window, "deep/b.rs");
    click("ok", window, cx);
    assert!(file.path("deep/b.rs").is_file());
    assert_eq!(open_tabs(window, cx), [2, 3, 4]);

    click(file.line("a.rs"), window, cx);
    cx.simulate_input(window, "x");
    file.pick("a.rs", RENAME, cx);
    cx.simulate_input(window, "c");
    click("ok", window, cx);
    assert!(!file.path("a.rs").exists());
    let moved = fs::read_dir(file.folder.path()).unwrap();
    let names: Vec<_> = moved.map(|one| one.unwrap().file_name()).collect();
    let moved = names.iter().filter_map(|name| name.to_str());
    let moved = moved.filter(|name| name.ends_with(".rs") || name.contains('c'));
    let moved = moved.collect::<Vec<_>>();
    assert_eq!(moved.len(), 1, "{names:?}");
    let new = fs::read_to_string(file.path(moved[0])).unwrap();
    assert_eq!(new, "xfn main() {}", "it was saved before");
    assert_eq!(open_tabs(window, cx), [2, 4, 5], "the tab went along");

    file.pick(moved[0], DELETE, cx);
    click("ok", window, cx);
    assert!(!file.path(moved[0]).exists());
    assert_eq!(open_tabs(window, cx), [2, 4]);
}
