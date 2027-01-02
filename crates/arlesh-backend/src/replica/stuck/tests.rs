//! The ledger of unfinished changes, told the time rather than waiting for it.

use std::time::{Duration, Instant};

use super::{Description, Ledger, Outcome, StuckReport};

const AFTER: Duration = Duration::from_secs(15);
const TICK: Duration = Duration::from_secs(1);

struct Clock {
    ledger: Ledger,
    now: Instant,
    told: Vec<StuckReport>,
}

impl Clock {
    fn new() -> Self {
        Self {
            ledger: Ledger::new(AFTER, TICK),
            now: Instant::now(),
            told: Vec::new(),
        }
    }

    /// Lets `seconds` pass, looking once a second as the watcher does.
    fn pass(&mut self, seconds: u64) {
        for _ in 0..seconds {
            self.now += TICK;
            self.look();
        }
    }

    fn look(&mut self) {
        if let Some(report) = self.ledger.observe(self.now) {
            self.told.push(report);
        }
    }

    fn submit(&mut self, name: &str) -> u64 {
        self.ledger.submit(Description::named(name))
    }

    /// The names on the strip now.
    fn shown(&self) -> Vec<String> {
        self.told
            .last()
            .map(|report| report.changes.iter().map(|c| c.name.clone()).collect())
            .unwrap_or_default()
    }

    fn saved(&self) -> Option<usize> {
        self.told.last().and_then(|report| report.saved)
    }

    /// The actor takes `id` and starts writing it.
    fn write(&mut self, id: u64) {
        self.ledger.busy(self.now);
        self.ledger.writing(id, self.now);
    }

    /// The actor finishes the write and sends it.
    fn send(&mut self, id: u64) {
        self.ledger.idle();
        self.ledger.sending(id, self.now);
    }
}

#[test]
fn a_write_under_the_limit_shows_nothing() {
    let mut clock = Clock::new();
    let id = clock.submit("paste");
    clock.write(id);

    clock.pass(14);
    clock.send(id);
    clock.ledger.answered(id, Outcome::Saved);
    clock.pass(30);

    assert!(clock.told.is_empty());
}

#[test]
fn a_write_that_does_not_finish_is_shown_with_what_waits_behind_it() {
    let mut clock = Clock::new();
    let stuck = clock.submit("paste");
    clock.write(stuck);
    clock.submit("update_task");
    clock.submit("create_info");

    clock.pass(15);

    assert_eq!(clock.shown(), ["paste", "update_task", "create_info"]);
    let report = clock.told.last().expect("a report");
    assert_eq!(report.changes[0].stuck_secs, Some(15));
    assert!(report.changes[1].stuck_secs.is_none());
    assert!(!report.changes[0].maybe_saved, "never sent");
}

#[test]
fn a_change_queued_behind_a_stuck_one_is_added_to_the_list() {
    let mut clock = Clock::new();
    let stuck = clock.submit("paste");
    clock.write(stuck);
    clock.pass(15);

    clock.submit("update_task");
    clock.pass(1);

    assert_eq!(clock.shown(), ["paste", "update_task"]);
}

#[test]
fn a_long_queue_that_keeps_moving_shows_nothing() {
    let mut clock = Clock::new();
    let ids: Vec<u64> = (0..10).map(|_| clock.submit("update_task")).collect();

    for id in ids {
        clock.write(id);
        clock.pass(5);
        clock.send(id);
        clock.pass(5);
        clock.ledger.answered(id, Outcome::Saved);
    }

    assert!(clock.told.is_empty());
}

#[test]
fn waking_from_sleep_does_not_count_the_time_asleep() {
    let mut clock = Clock::new();
    let id = clock.submit("paste");
    clock.write(id);
    clock.pass(3);

    clock.now += Duration::from_secs(8 * 3600);
    clock.look();

    assert!(clock.told.is_empty());
    clock.pass(12);
    assert_eq!(clock.shown(), ["paste"]);
}

#[test]
fn a_change_sent_and_unanswered_may_already_be_saved() {
    let mut clock = Clock::new();
    let first = clock.submit("paste");
    clock.write(first);
    clock.send(first);
    let second = clock.submit("update_task");
    clock.write(second);
    clock.ledger.idle();

    clock.pass(15);

    let report = clock.told.last().expect("a report");
    assert!(report.changes[0].maybe_saved);
    assert_eq!(report.changes[0].stuck_secs, Some(15));
    assert!(!report.changes[1].maybe_saved);
}

#[test]
fn an_answer_the_actor_is_too_stuck_to_read_still_counts() {
    let mut clock = Clock::new();
    let first = clock.submit("paste");
    clock.write(first);
    clock.send(first);
    let second = clock.submit("update_task");
    clock.write(second);

    clock.ledger.answered(first, Outcome::Saved);
    clock.pass(15);

    assert_eq!(clock.shown(), ["update_task"]);
}

#[test]
fn the_strip_goes_and_says_saved_once_everything_is() {
    let mut clock = Clock::new();
    let first = clock.submit("paste");
    clock.write(first);
    let second = clock.submit("update_task");
    clock.pass(20);

    clock.send(first);
    clock.pass(1);
    // Moving again, but not saved yet: no strip and no claim that it is.
    clock.ledger.answered(first, Outcome::Saved);
    clock.pass(1);
    assert!(clock.shown().is_empty());
    assert_eq!(clock.saved(), None);

    clock.write(second);
    clock.send(second);
    clock.ledger.answered(second, Outcome::Saved);
    clock.pass(1);

    assert!(clock.shown().is_empty());
    assert_eq!(clock.saved(), Some(2));
}

#[test]
fn a_change_dropped_while_stuck_is_never_called_saved() {
    let mut clock = Clock::new();
    let id = clock.submit("paste");
    clock.write(id);
    clock.pass(15);

    clock.ledger.idle();
    clock.ledger.dropped(id);
    clock.pass(1);

    assert!(clock.shown().is_empty());
    assert_eq!(clock.saved(), None);
}

#[test]
fn an_actor_stuck_outside_a_write_names_the_oldest_change() {
    let mut clock = Clock::new();
    clock.ledger.busy(clock.now);
    clock.submit("update_task");

    clock.pass(15);

    assert_eq!(clock.shown(), ["update_task"]);
}

#[test]
fn a_busy_actor_with_nothing_unsaved_shows_nothing() {
    let mut clock = Clock::new();
    clock.ledger.busy(clock.now);

    clock.pass(60);

    assert!(clock.told.is_empty());
}

#[test]
fn what_is_lost_if_closed_counts_the_ones_the_server_may_have_apart() {
    let mut clock = Clock::new();
    let first = clock.submit("paste");
    clock.write(first);
    clock.send(first);
    clock.submit("update_task");
    assert_eq!(clock.ledger.stuck_loss(), None);

    clock.pass(15);

    assert_eq!(clock.ledger.stuck_loss(), Some((1, 1)));
}
