//! What the models used, over time.

use std::{
    collections::BTreeMap,
    ops::{Add, AddAssign},
};

use jiff::{civil::Date, ToSpan as _, ZonedDateTime};
use rusty_core::protocol::Usage;

/// What was used. A provider that does not say how many tokens it used counts as none.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Used {
    /// What the models read, the cached part included.
    pub input: u64,
    /// What the provider still knew from the call before.
    pub cached: u64,
    /// What they wrote, thinking included.
    pub output: u64,
    /// In millionths of a dollar. Zero when no provider said it.
    pub cost: u64,
}

impl Used {
    /// What was read for the first time.
    pub fn new_input(&self) -> u64 {
        self.input.saturating_sub(self.cached)
    }

    /// Everything that was read and written.
    pub fn total(&self) -> u64 {
        self.input + self.output
    }
}

impl From<&Usage> for Used {
    fn from(usage: &Usage) -> Self {
        let number = |tokens: Option<rusty_core::protocol::Tokens>| tokens.map_or(0, |one| one.0);
        Self {
            input: number(usage.input),
            cached: number(usage.cached),
            output: number(usage.output),
            cost: usage.cost.as_ref().map_or(0, |cost| cost.0),
        }
    }
}

impl Add for Used {
    type Output = Self;

    fn add(self, more: Self) -> Self {
        Self {
            input: self.input + more.input,
            cached: self.cached + more.cached,
            output: self.output + more.output,
            cost: self.cost + more.cost,
        }
    }
}

impl AddAssign for Used {
    fn add_assign(&mut self, more: Self) {
        *self = *self + more;
    }
}

/// What one run used itself, without its helpers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Use {
    /// The day it began, where the user is.
    pub day: Date,
    pub model: String,
    pub used: Used,
}

/// Which days count.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Period {
    Today,
    Yesterday,
    /// So many days, today included.
    Last(i64),
    All,
    /// From the first day to the last one, both included.
    Between(Date, Date),
}

impl Period {
    /// The first day and the last one. `None` when every day counts.
    fn days(self, today: Date) -> Option<(Date, Date)> {
        let before = |days: i64| today.saturating_sub(days.days());
        match self {
            Self::Today => Some((today, today)),
            Self::Yesterday => Some((before(1), before(1))),
            Self::Last(days) => Some((before(days - 1), today)),
            Self::All => None,
            Self::Between(first, last) => Some((first, last)),
        }
    }
}

/// What was used in a period.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TokenUse {
    /// Every day from the first to the last one, also those without a run.
    pub days: Vec<Day>,
    /// The one that used most comes first.
    pub models: Vec<ModelUse>,
    pub total: Used,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Day {
    /// Such as "5 Jan".
    pub name: String,
    pub used: Used,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelUse {
    /// The provider and the model.
    pub model: String,
    pub runs: u64,
    pub used: Used,
}

/// Adds up what was used in a period.
pub fn token_use(uses: &[Use], period: Period) -> TokenUse {
    until(uses, period, ZonedDateTime::now().date())
}

pub(super) fn until(uses: &[Use], period: Period, today: Date) -> TokenUse {
    let days = period.days(today);
    let counts = |one: &&Use| days.is_none_or(|(first, last)| (first..=last).contains(&one.day));
    let uses: Vec<_> = uses.iter().filter(counts).collect();
    let mut found = TokenUse::default();
    let mut by_day = BTreeMap::<Date, Used>::new();
    let mut by_model = BTreeMap::<&str, ModelUse>::new();
    for one in &uses {
        found.total += one.used;
        *by_day.entry(one.day).or_default() += one.used;
        let model = by_model.entry(&one.model).or_insert_with(|| ModelUse {
            model: one.model.clone(),
            runs: 0,
            used: Used::default(),
        });
        model.runs += 1;
        model.used += one.used;
    }
    let begin = uses.iter().map(|one| one.day).min().unwrap_or(today);
    let (first, last) = days.unwrap_or((begin, today));
    let all_days = first.series(1.day()).take_while(|day| *day <= last);
    found.days = all_days
        .map(|day| Day {
            name: day.strftime("%-d %b").to_string(),
            used: by_day.get(&day).copied().unwrap_or_default(),
        })
        .collect();
    found.models = by_model.into_values().collect();
    found
        .models
        .sort_by_key(|one| std::cmp::Reverse(one.used.total()));
    found
}
