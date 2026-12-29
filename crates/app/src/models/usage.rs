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
#[derive(Debug, Clone, PartialEq)]
pub struct Limit {
    /// What it limits.
    pub label: String,
    /// How much is used, from 0 to 100, or more when extra use is allowed.
    pub used_percent: Option<f64>,
    /// When it starts again, such as "2 Jan, 14:00".
    pub starts_again: Option<String>,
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
    let again = limit.resets_at.and_then(|at| day(at.timestamp()));
    Limit {
        label: limit.label,
        used_percent: limit.used_percent,
        starts_again: again,
    }
}

fn day(seconds: i64) -> Option<String> {
    let time = Timestamp::from_second(seconds).ok()?;
    let time = time.to_zoned_datetime(TimeZone::system());
    Some(time.strftime("%-d %b, %H:%M").to_string())
}
