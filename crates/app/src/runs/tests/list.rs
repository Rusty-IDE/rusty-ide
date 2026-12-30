use std::time::Duration;

use rusty_core::protocol::{ConversationId, Cost, RunId, RunSummary, Timestamp, Tokens, Usage};
use uuid::Uuid;

use crate::runs::{words, Ending, Filter, Listed};

fn run(id: u128, chat: u128, seconds: std::ops::Range<u64>) -> RunSummary {
    let at = |seconds| Timestamp::UNIX_EPOCH + Duration::from_secs(seconds);
    RunSummary {
        run: RunId(Uuid::from_u128(id)),
        conversation: ConversationId(Uuid::from_u128(chat)),
        parent: None,
        task: "\nFix the tests\nplease".into(),
        model: Some("codex/large".into()),
        started: at(seconds.start),
        ended: Some(at(seconds.end)),
        outcome: Some("Completed".into()),
        model_calls: 1,
        tool_calls: 2,
        usage: Usage {
            input: Some(Tokens(100)),
            cached: Some(Tokens(80)),
            output: Some(Tokens(10)),
            thinking: None,
            cost: Some(Cost(5)),
        },
    }
}

fn helper(id: u128, chat: u128, parent: u128, seconds: std::ops::Range<u64>) -> RunSummary {
    RunSummary {
        parent: Some(ConversationId(Uuid::from_u128(parent))),
        ..run(id, chat, seconds)
    }
}

#[test]
fn a_helper_belongs_to_the_run_that_worked_when_it_began() {
    let stopped = RunSummary {
        outcome: Some("Cancelled".into()),
        ..run(3, 1, 20..30)
    };
    let all = [
        stopped,
        helper(5, 9, 8, 6..7),
        helper(4, 8, 1, 5..8),
        run(2, 1, 0..10),
    ];
    let listed = Listed::new(
        &all,
        &jiff::Timestamp::now().to_zoned_datetime(jiff::tz::TimeZone::system()),
    );
    let [second, first] = listed.runs.as_slice() else {
        panic!("{listed:?}")
    };
    assert_eq!(
        (first.helpers, first.used.total(), first.used.cost),
        (2, 330, 15)
    );
    assert_eq!((second.helpers, second.used.total()), (0, 110));
    assert_eq!(
        (second.ending, first.ending),
        (Ending::Stopped, Ending::Done)
    );
    assert_eq!(first.title, "Fix the tests");
    assert_eq!(first.took, Some(Duration::from_secs(10)));
    assert_eq!(listed.uses.len(), 4);

    let mut filter = Filter {
        text: " TESTS".into(),
        ending: Some(Ending::Done),
    };
    assert!(filter.fits(first) && !filter.fits(second));
    filter.text = "gpt".into();
    assert!(!filter.fits(first));
}

#[test]
fn numbers_are_written_for_people() {
    let duration = |millis| words::duration(Duration::from_millis(millis));
    assert_eq!(duration(350), "350 ms");
    assert_eq!(duration(4_290), "4.2 s");
    assert_eq!(duration(192_000), "3 min 12 s");
    assert_eq!(duration(3_900_000), "1 h 5 min");
    assert_eq!(words::tokens(950), "950");
    assert_eq!(words::tokens(12_340), "12.3k");
    assert_eq!(words::tokens(1_200_000), "1.2M");
    assert_eq!(words::cost(12_300), "$0.0123");
    assert_eq!(words::count(1, "tool"), "1 tool");
}
