//! When a write was made, as far as what it stamps is concerned.
//!
//! A client predicts a write and then sends it, so the server runs it a moment later than the
//! client did. Were each to stamp its own clock, no stamped row would ever settle as predicted.
//! The write's seed carries the moment of the press ([`crate::nodes::new_id`]), and both sides
//! stamp that, **within a bound**: the server does not take a caller's time on trust.
//!
//! The press's instant is taken when all of this holds, and the reader's own clock otherwise:
//!
//! * it is at most [`MAX_AGE`] old: enough for the trip and a short queue, so a client cannot
//!   backdate a write;
//! * it is at most [`MAX_AHEAD`] ahead: enough for two synced clocks to differ;
//! * it falls on the same Arlesh Day and in the same Part of Day as now, so what a write counts
//!   for never depends on the caller's clock.

use arlesh_rules::scopes::model::PartOfDay;
use chrono::{NaiveDateTime, TimeDelta, Timelike};

use crate::tasks::waits::day_of;

/// How long before now a press may have been made and still be what is stamped.
pub const MAX_AGE: TimeDelta = TimeDelta::seconds(10);

/// How far ahead of now the clock of the caller may be.
pub const MAX_AHEAD: TimeDelta = TimeDelta::seconds(2);

/// The instant a write made at `pressed` is stamped with by a reader whose clock says `now`.
pub fn stamped(pressed: Option<NaiveDateTime>, now: NaiveDateTime) -> NaiveDateTime {
    pressed
        .filter(|pressed| within_bounds(*pressed, now))
        .unwrap_or(now)
}

fn within_bounds(pressed: NaiveDateTime, now: NaiveDateTime) -> bool {
    let age = now - pressed;
    age <= MAX_AGE && -age <= MAX_AHEAD && window_of(pressed) == window_of(now)
}

fn window_of(at: NaiveDateTime) -> (chrono::NaiveDate, PartOfDay) {
    (day_of(at), PartOfDay::containing(at.hour()))
}

#[cfg(test)]
mod tests;
