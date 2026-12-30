use std::{sync::Arc, time::Duration};

use rusty_core::protocol::{
    Action, Approval, ApprovalRequest, ApprovalSource, CallDecision, CallId, Risk, RunEvent, RunId,
    RunOutcome, SavedEvent, Sequence, Timestamp, ToolCall, ToolName, WorkTime,
};
use serde_json::json;
use tokio::sync::Notify;

use crate::{
    chats::Steer,
    runs::{timeline::Steps, Content, Ending, How, Kind, Section, Step, Timeline},
    tests::{bench, Bench, Turn},
};

/// What the last run did.
async fn look(bench: &Bench) -> Timeline {
    let runs = bench.project.runs();
    let listed = runs.list().await.unwrap();
    runs.look(&listed.runs[0]).await.unwrap()
}

fn lines(timeline: &Timeline) -> Vec<(Kind, &str, How)> {
    let steps = timeline.steps.iter();
    let lines = steps.map(|step| (step.kind, step.name.as_str(), step.how));
    lines.collect()
}

fn section<'a>(step: &'a Step, title: &str) -> &'a Content {
    let mut found = step.sections.iter();
    let found = found.find(|section| section.title == title);
    let Some(Section { content, .. }) = found else {
        panic!("no {title} in {step:?}")
    };
    content
}

fn rows(step: &Step, title: &str) -> Vec<String> {
    let Content::Rows(rows) = section(step, title) else {
        panic!("{title} has no rows")
    };
    let rows = rows.iter();
    rows.map(|row| format!("{}|{}|{}", row.name, row.value, row.note))
        .collect()
}

fn touch() -> Turn {
    let command = json!({ "program": "touch", "arguments": ["new.txt"] });
    Turn::Call("run_command", command)
}

#[tokio::test]
async fn a_run_is_told_from_its_start_to_its_end() {
    let mut bench = bench(vec![touch(), Turn::Say("It is there.")]).await;
    bench.say("make a file");
    let request = bench.asks().await;
    let allow = request.ask().choices[0].reply.clone();
    request.answer(allow);
    bench.ends().await;

    let timeline = look(&bench).await;
    let expected = [
        (Kind::Note, "Start", How::Done),
        (Kind::Model, "Model", How::Done),
        (Kind::Tool, "run_command", How::Done),
        (Kind::Approval, "Permission", How::Done),
        (Kind::Model, "Model", How::Done),
    ];
    assert_eq!(lines(&timeline)[..5], expected);
    assert_eq!(timeline.steps.last().unwrap().about, "Done");
    assert!(timeline.steps.iter().all(|step| step.took.is_some()));

    let [_, asked, tool, permission, answer, ..] = timeline.steps.as_slice() else {
        panic!("{timeline:?}")
    };
    assert_eq!(
        (asked.about.as_str(), tool.about.as_str()),
        ("run_command", "touch new.txt")
    );
    assert_eq!(answer.about, "It is there.");
    assert_eq!(permission.about, "Allowed once by you: touch new.txt");
    assert_eq!(rows(tool, "What it did"), ["Ran|touch new.txt|exit code 0"]);
    assert_eq!(rows(tool, "Permission"), ["Allowed once by you||"]);
    // It waits for the answer while it works.
    assert!(permission.from == tool.from && permission.end() <= tool.end());
    assert!(rows(answer, "What it received").len() > 3);
    assert!(tool.saved().contains("\"ToolFinished\""));
}

#[tokio::test]
async fn a_run_that_works_has_a_step_without_an_end() {
    let go_on = Arc::new(Notify::new());
    let mut bench = bench(vec![Turn::WaitFor(go_on.clone(), "late")]).await;
    bench.say("wait");
    while bench.provider.bodies.lock().unwrap().is_empty() {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    let runs = bench.project.runs().list().await.unwrap().runs;
    assert_eq!((runs[0].ending, runs[0].took), (Ending::Working, None));
    let last = look(&bench).await.steps.pop().unwrap();
    assert_eq!(
        (last.kind, last.how, last.took),
        (Kind::Model, How::Working, None)
    );

    bench.project.chats().steer(bench.chat, Steer::Stop);
    assert_eq!(bench.ends().await.0, RunOutcome::Cancelled);
    let timeline = look(&bench).await;
    let open = timeline.steps.iter().filter(|step| step.took.is_none());
    assert_eq!(open.count(), 0);
    let end = timeline.steps.last().unwrap();
    assert_eq!(
        (end.how, end.about.as_str()),
        (How::Stopped, "You stopped it")
    );
}

#[tokio::test]
async fn the_steps_of_a_helper_are_inside_the_run() {
    let task = json!({ "task": "count the files" });
    let turns = vec![
        Turn::Call("start_agent", task),
        Turn::Say("three"),
        Turn::Say("There are three."),
    ];
    let mut bench = bench(turns).await;
    bench.say("how many files?");
    bench.ends().await;
    let timeline = look(&bench).await;
    let helper = timeline
        .steps
        .iter()
        .position(|step| step.kind == Kind::Helper);
    let helper = helper.unwrap_or_else(|| panic!("{:?}", lines(&timeline)));
    assert_eq!(timeline.steps[helper + 1].depth, 1);
    let runs = bench.project.runs().list().await.unwrap();
    assert_eq!((runs.runs.len(), runs.uses.len()), (1, 2));
    assert_eq!(runs.runs[0].helpers, 1);
}

fn at(seconds: u64) -> Timestamp {
    Timestamp::default() + Duration::from_secs(seconds)
}

/// The user allowed the call "a" something.
fn allowed() -> RunEvent {
    RunEvent::ApprovalAnswered {
        request: ApprovalRequest {
            call: Some(CallId("a".into())),
            action: Action::TypeLine {
                program: "make".into(),
                line: "yes".into(),
            },
            risk: Risk::Normal,
            grant: None,
        },
        approval: Approval::Once,
        from: ApprovalSource::User,
    }
}

#[test]
fn a_tool_that_waits_for_others_has_only_its_own_time() {
    let call = CallId("a".into());
    let decided = RunEvent::ToolDecided {
        call: call.clone(),
        decision: CallDecision::Run(ToolCall {
            call: call.clone(),
            tool: ToolName("run_command".into()),
            arguments: json!({ "program": "make" }),
        }),
    };
    let (from, to) = (at(10), at(20));
    let finished = RunEvent::ToolFinished {
        call,
        facts: vec![],
        worked: Some(WorkTime { from, to }),
    };
    let events = [
        (0, decided),
        (12, allowed()),
        (15, allowed()),
        (30, finished),
    ];
    let events = (1..)
        .zip(events)
        .map(|(number, (seconds, event))| SavedEvent {
            sequence: Sequence(number),
            at: at(seconds),
            event,
        });
    let run = RunId(uuid::Uuid::nil());
    let steps = Steps::new(at(0), run, 0, std::iter::empty()).read(events.collect());
    let times = steps
        .iter()
        .map(|step| (step.from.as_secs(), step.end().as_secs()));
    // The tool, and each time the user was asked.
    assert_eq!(times.collect::<Vec<_>>(), [(10, 20), (10, 12), (12, 15)]);
    assert_eq!(rows(&steps[0], "Time"), ["Waited for other tools|10.0 s|"]);
}
