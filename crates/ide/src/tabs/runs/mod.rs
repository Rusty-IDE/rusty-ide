//! What the agent did: every run, what happened in one of them step by step, and what the models used.
//!
//! `tab.rs` says what this is as a tab, and `view.rs` draws it: with `list.rs` for the runs, `timeline.rs` for the steps of one,
//! `details.rs` for the selected step, and `tokens.rs` for what was used over time.
//!
//! # State it owns
//! What is shown. The runs come from the [app](rusty_app::runs), which reads them again and again while one works. A run that
//! nobody works on is read once.

mod details;
mod list;
mod tab;
mod timeline;
mod tokens;
mod view;

use std::{sync::Arc, time::Duration};

use gpui_kit::{
    component::{
        calendar::Date,
        date_picker::{DatePickerEvent, DatePickerState},
        input::{InputEvent, InputState},
    },
    *,
};
use rusty_app::{
    projects::Project,
    runs::{Ending, Filter, Listed, Period, Run, RunId, Runs, Step, StepId, Timeline},
};

use crate::{shared::Shared, sidebar::OpenTab};

/// How often a run is read again while it works.
const EVERY: Duration = Duration::from_secs(1);

/// See the module.
pub struct RunsTab {
    runs: Arc<dyn Runs>,
    shared: Shared,
    listed: Listed,
    /// Why they could not be read.
    problem: Option<String>,
    page: Page,
    /// Which runs are in the list.
    filter: Filter,
    text: Entity<InputState>,
    /// The run whose steps are shown, in place of the list.
    open: Option<RunId>,
    timeline: Timeline,
    selected: Option<StepId>,
    /// Whether the selected step is shown as the core saved it.
    as_saved: bool,
    period: Period,
    dates: Entity<DatePickerState>,
    /// Whether the steps and the details fit beside each other.
    is_wide: bool,
    /// Whether an agent worked when it was looked at last.
    works: bool,
    _reads: Task<()>,
    _follows: [Subscription; 3],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Page {
    Runs,
    Tokens,
}

impl EventEmitter<OpenTab> for RunsTab {}

impl RunsTab {
    pub fn new(
        project: &Project,
        shared: Shared,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let text = cx.new(|cx| InputState::new(window, cx).placeholder("Find a run"));
        let dates = cx.new(|cx| DatePickerState::range(window, cx));
        let follows = [
            cx.observe(&shared.state, |tab, _, cx| tab.follow_state(cx)),
            cx.subscribe(&text, |tab, text, event, cx| {
                if matches!(event, InputEvent::Change) {
                    tab.filter.text = text.read(cx).value().to_string();
                    cx.notify();
                }
            }),
            cx.subscribe(&dates, |tab, _, event, cx| {
                let DatePickerEvent::Change(dates) = event;
                if let (Some(first), Some(last)) = (dates.start(), dates.end()) {
                    tab.period = Period::Between(first.date(), last.date());
                    cx.notify();
                }
            }),
        ];
        let mut tab = Self {
            runs: project.runs().clone(),
            shared,
            listed: Listed::default(),
            problem: None,
            page: Page::Runs,
            filter: Filter::default(),
            text,
            open: None,
            timeline: Timeline::default(),
            selected: None,
            as_saved: false,
            period: Period::Last(7),
            dates,
            is_wide: true,
            works: false,
            _reads: Task::ready(()),
            _follows: follows,
        };
        tab.read(cx);
        tab
    }

    /// An agent began or ended its work, or the user wants to see a run.
    fn follow_state(&mut self, cx: &mut Context<Self>) {
        let state = self.shared.state.read(cx);
        let works = !state.working.is_empty();
        if works != self.works || state.show_run.is_some() {
            self.works = works;
            self.read(cx);
        }
    }

    /// Reads the runs, and the steps of the open one. Goes on with that as long as an agent works.
    fn read(&mut self, cx: &mut Context<Self>) {
        let runs = self.runs.clone();
        self._reads = cx.spawn(async move |tab, cx| loop {
            let listed = runs.list().await;
            let wanted = tab.update(cx, |tab, cx| tab.take_list(listed, cx));
            let Ok(wanted) = wanted else {
                return;
            };
            if let Some(run) = wanted {
                let timeline = runs.look(&run).await;
                let taken = tab.update(cx, |tab, cx| tab.take_timeline(run.id, timeline, cx));
                if taken.is_err() {
                    return;
                }
            }
            let goes_on = tab.read_with(cx, |tab, _| tab.goes_on());
            if !goes_on.unwrap_or_default() {
                return;
            }
            cx.background_executor().timer(EVERY).await;
        });
    }

    fn goes_on(&self) -> bool {
        let mut runs = self.listed.runs.iter();
        self.works || runs.any(|run| run.ending == Ending::Working)
    }

    /// Returns the run whose steps are to be read.
    fn take_list(&mut self, listed: Result<Listed, String>, cx: &mut Context<Self>) -> Option<Run> {
        cx.notify();
        match listed {
            Ok(listed) => {
                self.listed = listed;
                self.problem = None;
            }
            Err(why) => self.problem = Some(why),
        }
        if let Some(chat) = self.shared.app.state.now().show_run {
            let mut runs = self.listed.runs.iter();
            if let Some(id) = runs.find(|run| run.chat == chat).map(|run| run.id) {
                self.shared.app.state.change(|state| state.show_run = None);
                self.page = Page::Runs;
                self.show(Some(id));
            }
        }
        self.run().cloned()
    }

    fn take_timeline(
        &mut self,
        run: RunId,
        timeline: Result<Timeline, String>,
        cx: &mut Context<Self>,
    ) {
        // Perhaps the user went to another one meanwhile.
        if self.open != Some(run) {
            return;
        }
        match timeline {
            Ok(timeline) => self.timeline = timeline,
            Err(why) => self.problem = Some(why),
        }
        cx.notify();
    }

    /// Shows the steps of a run, or the list again.
    fn show(&mut self, run: Option<RunId>) {
        if self.open != run {
            self.open = run;
            self.timeline = Timeline::default();
            self.selected = None;
        }
    }

    fn open(&mut self, run: Option<RunId>, cx: &mut Context<Self>) {
        self.show(run);
        self.read(cx);
        cx.notify();
    }

    fn run(&self) -> Option<&Run> {
        let mut runs = self.listed.runs.iter();
        runs.find(|run| Some(run.id) == self.open)
    }

    fn select(&mut self, step: Option<StepId>, cx: &mut Context<Self>) {
        self.selected = step;
        self.as_saved = false;
        cx.notify();
    }

    fn selected(&self) -> Option<&Step> {
        let mut steps = self.timeline.steps.iter();
        steps.find(|step| Some(step.id) == self.selected)
    }

    fn use_period(&mut self, period: Period, window: &mut Window, cx: &mut Context<Self>) {
        self.period = period;
        self.dates.update(cx, |dates, cx| {
            dates.set_date(Date::Range(None, None), window, cx);
        });
        cx.notify();
    }
}
