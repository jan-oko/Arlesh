//! **Compound**, where it touches the database: drawing a board's waits and settling its compound
//! Tasks ([`settle`]), and keeping a derived status when compound is switched off
//! ([`keep_derived_status`]).
//!
//! The rule itself — what a compound Task reads as, and when one is blocked — is pure and lives in
//! [`crate::tasks::rules::compound`]. Its public names are re-exported here, so callers did not
//! change when it moved (ADR 0010).

use chrono::NaiveDateTime;

use crate::{
    capacity::blocks::Blocking,
    database::session::{Db, SessionMode, Transactional},
    error::AppError,
    flows::occurrences::Horizon,
    mindmap::{model::MindmapLoad, rules::derive_board, sources::BoardSources},
    nodes::{board::StoredBoard, id::NodeId, waits::WaitData},
};

use super::{
    error::TaskError,
    model::{Status, TaskId, UpdateTaskRequest},
    rules::{
        ancestry::AncestryIndex, compound::settle_in, gestures::SubItems, leaf::reads_as_stored,
        subtree,
    },
    scope_rules,
};

pub use super::rules::compound::{
    apply, blocked, commitment_reading, derive, expectation_reading, goal_reading, parent_reading,
    progress, subtree_of, task_reading, Board, Governance, Outcome, Rows, Settled,
};

pub mod instants;

/// Draws the board's waits and derives every compound Task's status, until the two agree.
///
/// A board with no compound Task costs exactly the one wait derivation it always did; one with
/// some also reads the ancestry index each compound Task's governance is climbed over.
#[tracing::instrument(skip(db, board))]
pub async fn settle<M: SessionMode>(
    db: &mut Db<M>,
    now: NaiveDateTime,
    board: Board<'_>,
) -> Result<Settled, AppError> {
    let waits = WaitData::read(db).await?;
    let ancestry = if board.tasks.iter().any(|task| task.compound) {
        scope_rules::ancestry_index(db).await?
    } else {
        AncestryIndex::default()
    };
    settle_in(&waits.sources(), &ancestry, now, board)
}

/// Names the status a compound Task — stored, or a Habit occurrence — is showing, when `request`
/// switches its compound off without naming one — so switching it off **keeps** that status, in
/// the same write, and one undo takes both back. A request that names a status is taken at its
/// word, and any other request is left alone.
#[tracing::instrument(skip(db, request))]
pub async fn keep_derived_status(
    db: &mut Db<Transactional>,
    id: &NodeId,
    request: &mut UpdateTaskRequest,
    now: NaiveDateTime,
) -> Result<(), AppError> {
    if request.compound != Some(false) || request.status.is_some() {
        return Ok(());
    }
    // A stored row says for itself whether it is compound, without deriving the board.
    if let Some(row) = id.stored() {
        if !db.tasks().get(TaskId(row)).await?.compound {
            return Ok(());
        }
    }
    request.status = crate::mindmap::load(db, now)
        .await?
        .tasks
        .iter()
        .find(|task| task.id == *id && task.compound)
        .map(|task| task.status.stored());
    Ok(())
}

/// The [`SubItems`] of the Task `id` on a loaded board.
fn read_sub_items(load: &MindmapLoad, id: &NodeId) -> SubItems {
    subtree_of(
        &Rows {
            tasks: &load.tasks,
            checks: &[],
            goals: &load.goals,
            commitments: &load.commitments,
            expectations: &load.expectations,
            waits: &[],
            lifecycles: &load.lifecycles,
            wait_lifecycles: &[],
            settled: &std::collections::HashSet::new(),
            instants: &std::collections::HashMap::new(),
        },
        id,
    )
}

/// A Task as the board serves it, and what its sub-items say about it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Served {
    /// The status the board shows: derived where the Task reads from its sub-items.
    pub status: Status,
    /// What its sub-items say.
    pub sub_items: SubItems,
}

/// The stored Task `id` when the board serves it exactly as its row says, and nothing is counted
/// beneath it — so its reading and its sub-items can be had without deriving the whole board.
///
/// Which Tasks those are is [`reads_as_stored`]'s to say. A leaf's [`SubItems`] are the default,
/// which is what counting an empty subtree gives. `None` for anything else, and for a Task the
/// table does not hold, which the board answers for itself.
async fn stored_leaf(
    db: &mut Db<Transactional>,
    id: &NodeId,
) -> Result<Option<super::model::Task>, AppError> {
    let Some(row) = id.stored() else {
        return Ok(None);
    };
    let task = match db.tasks().get(TaskId(row)).await {
        Ok(task) => task,
        Err(TaskError::TaskNotFound(_)) => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    let has_beneath = db.tasks().has_children(TaskId(row)).await?;
    Ok(reads_as_stored(&task, has_beneath).then_some(task))
}

/// The board as it says how the stored Task `id` reads: derived from the Task's own part of the
/// stored board ([`subtree::cut`]) rather than all of it. `None` for a Task that part cannot speak
/// for, and for one that is not stored.
async fn own_part(
    db: &mut Db<Transactional>,
    id: &NodeId,
    now: NaiveDateTime,
) -> Result<Option<MindmapLoad>, AppError> {
    let Some(row) = id.stored() else {
        return Ok(None);
    };
    let domains = db.domains().list(None).await?;
    let flows = db.flows().list().await?;
    let related = subtree::related(&db.tasks().content_links().await?, row);
    let stored = StoredBoard::read_related(db, &related).await?;
    let Ok(stored) = subtree::cut(stored, &domains, &flows, row) else {
        return Ok(None);
    };
    derive_board(
        BoardSources::of_stored(domains, stored),
        now,
        Horizon::default(),
        Blocking::default(),
    )
    .map(Some)
}

/// The Task `id` as a load serves it — what it reads, and what its sub-items say. A press cycles
/// from what the Task **reads**, not from the status it stores. `None` when the board does not
/// hold the Task.
#[tracing::instrument(skip(db))]
pub async fn serve(
    db: &mut Db<Transactional>,
    id: &NodeId,
    now: NaiveDateTime,
) -> Result<Option<Served>, AppError> {
    if let Some(served) = serve_without_the_board(db, id, now).await? {
        return Ok(Some(served));
    }
    serve_from_board(db, id, now).await
}

/// [`serve`] for a Task that can be read without deriving the whole board: a leaf from its row,
/// and another stored Task from its own part of the board. `None` for the rest, and for an id that
/// names no stored Task.
#[tracing::instrument(skip(db))]
pub async fn serve_without_the_board(
    db: &mut Db<Transactional>,
    id: &NodeId,
    now: NaiveDateTime,
) -> Result<Option<Served>, AppError> {
    if let Some(task) = stored_leaf(db, id).await? {
        return Ok(Some(Served {
            status: task.status,
            sub_items: SubItems::default(),
        }));
    }
    Ok(own_part(db, id, now)
        .await?
        .and_then(|load| served_in(&load, id)))
}

/// What `load` says of the Task `id`.
fn served_in(load: &MindmapLoad, id: &NodeId) -> Option<Served> {
    load.tasks
        .iter()
        .find(|task| task.id == *id)
        .map(|task| Served {
            status: task.status,
            sub_items: read_sub_items(load, id),
        })
}

/// [`serve`] read off the derived board, whatever the Task is.
async fn serve_from_board(
    db: &mut Db<Transactional>,
    id: &NodeId,
    now: NaiveDateTime,
) -> Result<Option<Served>, AppError> {
    let load = crate::mindmap::load(db, now).await?;
    Ok(served_in(&load, id))
}

/// Refuses setting the Task `id` Done while a counted sub-item is not ([`TaskError::OpenSubItems`]).
/// A Task that already reads Done is left as it is: nothing changes retroactively, so a parent
/// already Done with an open child stays Done, and writing Done again to it is no change. A
/// Compound Task is refused any status by [`TaskError::CompoundStatus`] instead.
#[tracing::instrument(skip(db))]
pub async fn require_closed(
    db: &mut Db<Transactional>,
    id: &NodeId,
    now: NaiveDateTime,
) -> Result<(), AppError> {
    // A leaf has no open sub-item, so there is nothing to refuse: no need to derive the board.
    if stored_leaf(db, id).await?.is_some() {
        return Ok(());
    }
    match own_part(db, id, now).await? {
        Some(load) => require_closed_in(&load, id),
        None => require_closed_from_board(db, id, now).await,
    }
}

/// [`require_closed`] read off the derived board, whatever the Task is.
async fn require_closed_from_board(
    db: &mut Db<Transactional>,
    id: &NodeId,
    now: NaiveDateTime,
) -> Result<(), AppError> {
    let load = crate::mindmap::load(db, now).await?;
    require_closed_in(&load, id)
}

/// [`require_closed`]'s rule, over the board `load`.
fn require_closed_in(load: &MindmapLoad, id: &NodeId) -> Result<(), AppError> {
    let Some(task) = load.tasks.iter().find(|task| task.id == *id) else {
        return Ok(());
    };
    // A Compound Task has no status to write at all; its own refusal says so.
    if task.status.is_done() || task.compound {
        return Ok(());
    }
    match read_sub_items(load, id).open {
        0 => Ok(()),
        open => Err(TaskError::OpenSubItems { open }.into()),
    }
}

#[cfg(test)]
mod tests;
