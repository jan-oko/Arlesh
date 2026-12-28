//! Which stored Tasks a board load serves exactly as their row says, so a status press can read one
//! without deriving the board ([`crate::tasks::compound::serve`]).
//!
//! A board load changes a Task's status in two places, and both read only what lies beneath it:
//! [`crate::tasks::rules::compound`] (a Compound Task's status, and a parent raised by its
//! sub-items) and [`crate::tasks::rules::review`] (an open question beneath an Agentic Task reads
//! Review). A change to either that reads anything else must change [`reads_as_stored`] too; the
//! corpus in `tasks/compound/tests.rs` fails if they disagree. A Task with something beneath it is
//! read from that part of the board instead ([`crate::tasks::rules::subtree`]).

use crate::tasks::model::Task;

/// Whether a board load serves `task` with the status its row holds and no sub-items.
/// `has_beneath` says whether anything hangs directly beneath it: a Task, Goal, Commitment or
/// Expectation row (a question included), or a Flow aimed at it. A Compound Task's status is
/// derived, and an Asynchronous one has check Tasks drawn beneath it that no row shows.
pub fn reads_as_stored(task: &Task, has_beneath: bool) -> bool {
    !task.compound && !task.asynchronous && !has_beneath
}
