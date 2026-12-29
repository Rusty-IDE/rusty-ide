//! One terminal.

use std::{
    borrow::Cow,
    io,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError},
};

use alacritty_terminal::{
    event::{Event, EventListener},
    event_loop::{EventLoop, EventLoopSender, Msg},
    grid::Scroll,
    index::{Point, Side},
    selection::{Selection, SelectionType},
    sync::FairMutex,
    term::{point_to_viewport, viewport_to_point, Config, TermMode},
    tty::Pty,
    Term,
};
use tokio::sync::watch;

use super::{Cell, IsBusy, Key, Mouse, Screen, Size};

/// See the module above. The shell and its programs are ended when it is dropped.
pub struct Terminal {
    pub(super) term: Arc<FairMutex<Term<Listener>>>,
    /// Where it was started.
    pub(super) folder: PathBuf,
    shell: EventLoopSender,
    is_busy: IsBusy,
    news: watch::Receiver<News>,
    copied: Arc<Mutex<Option<String>>>,
}

/// How the terminal is. It is sent again when there is something new on the screen.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct News {
    /// What the program in it calls it.
    pub title: Option<String>,
    /// The shell ended. Whether it did so without a problem.
    pub ended: Option<bool>,
}

/// What a click selects.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Select {
    Letters,
    Words,
    Lines,
}

impl Terminal {
    /// Reads and writes on a thread of its own.
    pub(super) fn new(pty: Pty, is_busy: IsBusy, folder: &Path, size: Size) -> io::Result<Self> {
        let (tells, news) = watch::channel(News::default());
        let listener = Listener(Arc::new(Hears {
            tells,
            shell: OnceLock::new(),
            copied: Arc::default(),
        }));
        // By default it keeps 10000 lines, and programs can write to the clipboard but not read it.
        let term = Term::new(Config::default(), &size, listener.clone());
        let term = Arc::new(FairMutex::new(term));
        let works = EventLoop::new(term.clone(), listener.clone(), pty, true, false)?;
        let shell = works.channel();
        listener.0.shell.get_or_init(|| shell.clone());
        // The thread ends the shell when it ends itself, and nobody has to wait for that.
        drop(works.spawn());
        Ok(Self {
            term,
            folder: folder.into(),
            shell,
            is_busy,
            news,
            copied: listener.0.copied.clone(),
        })
    }

    pub fn news(&self) -> watch::Receiver<News> {
        self.news.clone()
    }

    /// Whether a program runs that would be stopped.
    pub fn is_busy(&self) -> bool {
        (self.is_busy)()
    }

    /// What to show now.
    pub fn screen(&self) -> Screen {
        Screen::of(&self.term.lock())
    }

    /// What a program wants to have in the clipboard, once.
    pub fn take_copied(&self) -> Option<String> {
        lock(&self.copied).take()
    }

    pub fn resize(&self, size: Size) {
        self.term.lock().resize(size);
        self.tell(Msg::Resize(size.into()));
    }

    /// The user typed text.
    pub fn write(&self, text: &str) {
        self.send(text.to_owned().into_bytes());
    }

    /// The user pressed a key. `false` when it is one that types text, or one that a terminal does not know.
    pub fn press(&self, key: &Key<'_>) -> bool {
        let mode = *self.term.lock().mode();
        let bytes = key.bytes(mode);
        let is_known = bytes.is_some();
        self.send(bytes.unwrap_or_default());
        is_known
    }

    /// Programs that know about it can tell pasted text from typed text, so that a pasted line is not run at once.
    pub fn paste(&self, text: &str) {
        let is_told = self.term.lock().mode().contains(TermMode::BRACKETED_PASTE);
        let text = if is_told {
            // Text that ends the paste itself could run a command.
            format!("\x1b[200~{}\x1b[201~", text.replace('\x1b', ""))
        } else {
            text.replace("\r\n", "\r").replace('\n', "\r")
        };
        self.send(text.into_bytes());
    }

    /// The user did something with the mouse. `false` when the program does not want to know.
    pub fn mouse(&self, mouse: &Mouse) -> bool {
        let mode = *self.term.lock().mode();
        let bytes = mouse.bytes(mode);
        let is_wanted = bytes.is_some();
        self.tell_bytes(bytes.unwrap_or_default());
        is_wanted
    }

    /// Goes up in what was printed, or down with a negative number.
    pub fn scroll(&self, lines: i32) {
        self.term.lock().scroll_display(Scroll::Delta(lines));
    }

    /// Forgets everything but the line with the cursor.
    pub fn clear(&self) {
        self.term.lock().grid_mut().clear_history();
        // Every shell and most programs draw themselves again then.
        self.write("\x0c");
    }

    /// Begins to select here.
    pub fn select(&self, cell: Cell, side: Side, what: Select) {
        let mut term = self.term.lock();
        let kind = match what {
            Select::Letters => SelectionType::Simple,
            Select::Words => SelectionType::Semantic,
            Select::Lines => SelectionType::Lines,
        };
        let point = cell.point(term.grid().display_offset());
        term.selection = Some(Selection::new(kind, point, side));
    }

    /// Selects up to here.
    pub fn select_to(&self, cell: Cell, side: Side) {
        let mut term = self.term.lock();
        let point = cell.point(term.grid().display_offset());
        if let Some(selection) = &mut term.selection {
            selection.update(point, side);
        }
    }

    /// The selected text, unless it is empty.
    pub fn selected(&self) -> Option<String> {
        let text = self.term.lock().selection_to_string();
        text.filter(|text| !text.is_empty())
    }

    /// Whoever types wants to see it.
    fn send(&self, bytes: Vec<u8>) {
        if bytes.is_empty() {
            return;
        }
        let mut term = self.term.lock();
        term.scroll_display(Scroll::Bottom);
        term.selection = None;
        drop(term);
        self.tell_bytes(bytes);
    }

    fn tell_bytes(&self, bytes: Vec<u8>) {
        // The library stops working when it gets nothing to write.
        if !bytes.is_empty() {
            self.tell(Msg::Input(Cow::Owned(bytes)));
        }
    }

    /// Fails only when the shell has ended, and then nobody listens any more.
    fn tell(&self, message: Msg) {
        self.shell.send(message).ok();
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        self.tell(Msg::Shutdown);
    }
}

impl Cell {
    /// The same place, counted with the lines above.
    pub(super) fn point(self, lines_above: usize) -> Point {
        let column = self.column.into();
        viewport_to_point(lines_above, Point::new(self.line, column))
    }

    /// `None` when it is not shown now.
    pub(super) fn of(point: Point, lines_above: usize) -> Option<Self> {
        let point = point_to_viewport(lines_above, point)?;
        Some(Self {
            line: point.line,
            column: point.column.0,
        })
    }
}

/// Hears what the library says, on the thread of the terminal.
#[derive(Clone)]
pub(super) struct Listener(Arc<Hears>);

struct Hears {
    tells: watch::Sender<News>,
    /// Is there as soon as the thread runs.
    shell: OnceLock<EventLoopSender>,
    copied: Arc<Mutex<Option<String>>>,
}

impl EventListener for Listener {
    fn send_event(&self, event: Event) {
        let hears = &self.0;
        match event {
            Event::Wakeup => hears.tells.send_modify(|_| ()),
            Event::Title(title) => hears.tells.send_modify(|news| news.title = Some(title)),
            Event::ResetTitle => hears.tells.send_modify(|news| news.title = None),
            Event::ChildExit(status) => {
                hears
                    .tells
                    .send_modify(|news| news.ended = Some(status.success()));
            }
            Event::ClipboardStore(_, text) => {
                *lock(&hears.copied) = Some(text);
                hears.tells.send_modify(|_| ());
            }
            // The answer to a question of the program.
            Event::PtyWrite(text) => {
                if let Some(shell) = hears.shell.get() {
                    shell.send(Msg::Input(Cow::Owned(text.into_bytes()))).ok();
                }
            }
            // We do not make sounds, and the rest is about windows of Alacritty.
            _ => {}
        }
    }
}

/// A panic elsewhere leaves nothing half done here.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
