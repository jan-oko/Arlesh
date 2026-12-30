//! How long something put off waits: a swiped notification of a Task in progress, and **Ask
//! later**. One setting of each device, held by the device. See `docs/spec/notifications.md`,
//! *Snooze time*.

/// The snooze of a device that says nothing.
pub const DEFAULT_MINUTES: i64 = 60;
/// The shortest snooze a device may ask for.
pub const MIN_MINUTES: i64 = 5;
/// The longest: a day.
pub const MAX_MINUTES: i64 = 1440;

/// The minutes to snooze for, from what a device `asked`: a missing or out of range value is
/// [`DEFAULT_MINUTES`].
pub fn minutes(asked: Option<i64>) -> i64 {
    asked
        .filter(|one| (MIN_MINUTES..=MAX_MINUTES).contains(one))
        .unwrap_or(DEFAULT_MINUTES)
}

#[cfg(test)]
mod tests;
