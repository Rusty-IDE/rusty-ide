use jiff::civil::{date, Date};

use crate::runs::{tokens::until, Period, Use, Used};

const TODAY: Date = date(2026, 12, 30);

fn used(day: Date, model: &str, output: u64) -> Use {
    Use {
        day,
        model: model.into(),
        used: Used {
            input: 10,
            cached: 4,
            output,
            cost: 0,
        },
    }
}

fn uses() -> Vec<Use> {
    vec![
        used(TODAY, "small", 1),
        used(date(2026, 12, 28), "large", 5),
        used(date(2026, 12, 28), "small", 2),
        used(date(2026, 11, 1), "large", 7),
    ]
}

#[test]
fn a_day_without_a_run_is_there_too() {
    let week = until(&uses(), Period::Last(3), TODAY);
    let days: Vec<_> = week
        .days
        .iter()
        .map(|day| (day.name.as_str(), day.used.output))
        .collect();
    assert_eq!(days, [("28 Dec", 7), ("29 Dec", 0), ("30 Dec", 1)]);
    let models: Vec<_> = week
        .models
        .iter()
        .map(|one| (one.model.as_str(), one.runs))
        .collect();
    assert_eq!(models, [("small", 2), ("large", 1)]);
    assert_eq!((week.total.new_input(), week.total.total()), (18, 38));
}

#[test]
fn every_period_has_its_days() {
    let output = |period| until(&uses(), period, TODAY).total.output;
    assert_eq!(output(Period::Today), 1);
    assert_eq!(output(Period::Yesterday), 0);
    assert_eq!(output(Period::All), 15);
    let november = Period::Between(date(2026, 11, 1), date(2026, 11, 30));
    assert_eq!(output(november), 7);
    assert_eq!(until(&uses(), Period::All, TODAY).days.len(), 60);
    assert_eq!(until(&[], Period::All, TODAY).days.len(), 1);
}
