//! How much of a subscription is used.

use jiff::{tz::TimeZone, Timestamp};
use rusty_core::models::{Quota, QuotaLimit};

/// What a provider tells about a subscription.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Usage {
    /// The name of the subscription.
    pub subscription: Option<String>,
    pub limits: Vec<Limit>,
}

/// One limit, such as the requests of a month.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Limit {
    /// What it limits.
    pub label: String,
    /// How much is left, from 0 to 100.
    pub left_percent: Option<f64>,
    /// The same in numbers, such as "240 of 300 left" or "Unlimited". Empty when the provider tells none.
    pub amounts: String,
    /// When it starts again, such as "2 Jan, 14:00".
    pub starts_again: Option<String>,
}

impl Usage {
    /// The limit that the user reaches first.
    pub fn tightest(&self) -> Option<&Limit> {
        let known = self.limits.iter();
        let known = known.filter_map(|limit| Some((limit, limit.left_percent?)));
        let tightest = known.min_by(|a, b| a.1.total_cmp(&b.1));
        tightest.map(|(limit, _)| limit)
    }

    /// All of it in a few letters.
    pub fn in_short(&self) -> String {
        match self.tightest().and_then(|limit| limit.left_percent) {
            Some(left) => format!("{left:.0}% left"),
            None if self.limits.is_empty() => String::new(),
            None => self.limits[0].amounts.clone(),
        }
    }
}

impl From<Quota> for Usage {
    fn from(quota: Quota) -> Self {
        let limits = quota.limits.into_iter().map(limit);
        Self {
            subscription: quota.subscription,
            limits: limits.collect(),
        }
    }
}

fn limit(limit: QuotaLimit) -> Limit {
    let left = limit.used_percent.map(|used| (100. - used).clamp(0., 100.));
    Limit {
        amounts: amounts(&limit),
        starts_again: limit.resets_at.and_then(|at| day(at.timestamp())),
        label: limit.label,
        left_percent: left,
    }
}

fn amounts(limit: &QuotaLimit) -> String {
    if limit.is_unlimited {
        return "Unlimited".into();
    }
    let left = match (limit.left, limit.total) {
        (Some(left), Some(total)) => Some(format!("{} of {} left", number(left), number(total))),
        (Some(left), None) => Some(format!("{} left", number(left))),
        (None, _) => None,
    };
    let extra = limit.extra_used.filter(|used| *used > 0.);
    let extra = extra.map(|used| format!("{} used beyond it", number(used)));
    left.into_iter().chain(extra).collect::<Vec<_>>().join(", ")
}

/// With at most two digits after the point, and none when they are zero.
fn number(number: f64) -> String {
    let text = format!("{number:.2}");
    text.trim_end_matches('0').trim_end_matches('.').into()
}

fn day(seconds: i64) -> Option<String> {
    let time = Timestamp::from_second(seconds).ok()?;
    let time = time.to_zoned_datetime(TimeZone::system());
    Some(time.strftime("%-d %b, %H:%M").to_string())
}

/// The time of the day, such as "14:05".
pub(super) fn time_now() -> String {
    let now = Timestamp::now().to_zoned_datetime(TimeZone::system());
    now.strftime("%H:%M").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_limit_that_is_reached_first_stands_for_all() {
        let limit = |used_percent, left| QuotaLimit {
            label: "Requests".into(),
            used_percent,
            left,
            total: Some(300.),
            extra_used: Some(1.5),
            ..QuotaLimit::default()
        };
        let unlimited = QuotaLimit {
            is_unlimited: true,
            ..QuotaLimit::default()
        };
        let quota = |limits| Quota {
            subscription: None,
            limits,
        };
        let all = vec![
            unlimited.clone(),
            limit(Some(28.), Some(216.25)),
            limit(Some(3.), None),
        ];
        let usage = Usage::from(quota(all));
        assert_eq!(usage.in_short(), "72% left");
        let tightest = usage.tightest().unwrap();
        assert_eq!(tightest.amounts, "216.25 of 300 left, 1.5 used beyond it");
        let usage = Usage::from(quota(vec![unlimited]));
        assert_eq!(usage.in_short(), "Unlimited");
        assert_eq!(Usage::default().in_short(), "");
        // More than all of it can be used.
        let usage = Usage::from(quota(vec![limit(Some(104.), Some(0.))]));
        assert_eq!(usage.in_short(), "0% left");
    }
}
