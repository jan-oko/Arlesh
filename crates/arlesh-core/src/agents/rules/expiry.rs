//! When an unused Agent is removed, and how often a session's activity is written down.
//!
//! A top-level Agent that holds no Claim and has not been heard from for [`UNSEEN_DAYS`] days is
//! a leftover (a session that attached and never claimed): the server removes it. An Agent that
//! holds a Claim, active or paused, is never removed this way, and nor is one with a child that
//! still holds a Claim.

use chrono::{Duration, NaiveDateTime};

#[cfg(test)]
mod tests;

/// How many days without a sign of life make a Claim-less Agent a leftover.
pub const UNSEEN_DAYS: i64 = 7;

/// How long a session's activity may go unwritten: a call is noted only when the last note is
/// older than this, so a busy session does not write on every call.
pub fn activity_interval() -> Duration {
    Duration::minutes(30)
}

/// What the expiry rule needs to know about one top-level Agent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Standing {
    /// Whether the Agent holds a Claim of its own, active or paused.
    pub holds_claim: bool,
    /// Whether any of its children holds a Claim.
    pub child_holds_claim: bool,
    /// When it was last heard from, or when it was made if never.
    pub last_seen: NaiveDateTime,
}

/// Whether the Agent is a leftover at `now`: no Claim, no child holding one, and unseen for
/// [`UNSEEN_DAYS`] days.
pub fn expired(agent: Standing, now: NaiveDateTime) -> bool {
    !agent.holds_claim
        && !agent.child_holds_claim
        && now - agent.last_seen >= Duration::days(UNSEEN_DAYS)
}

/// Whether a session whose activity was last written at `last_noted` should write it again at
/// `now`.
pub fn activity_due(last_noted: Option<NaiveDateTime>, now: NaiveDateTime) -> bool {
    last_noted.is_none_or(|noted| now - noted >= activity_interval())
}
