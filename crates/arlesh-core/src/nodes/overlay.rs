//! The per-kind **overlays**: what makes one derived row differ from its template.
//!
//! One table per kind (`task_overlays`, `goal_overlays`, `commitment_overlays`), mirroring that
//! kind's columns and keyed by the occurrence's value key (migration 0060). A NULL column inherits
//! the template's value; a `*_set` flag marks a column overridden **to** NULL where NULL is itself
//! a value. A row whose every column inherits says nothing, and is deleted rather than kept — so
//! an occurrence nobody has touched has no row at all, and storage stays proportional to
//! divergences (ADR 0002).
//!
//! Reads are by Habit, since the virtual tables derive a Habit's occurrences together; writes
//! replace one occurrence's whole row, read-modify-write, inside the caller's transaction.

use crate::nodes::id::RowId;
use crate::nodes::new_id::new_row_id;
use std::collections::HashMap;

use sqlx::SqliteConnection;

use super::key::{CheckKey, OccurrenceKey};
use crate::scopes::{db::DbScopeKey, key::ScopeKey};
use crate::tasks::model::{AgenticBrief, AsyncTemplate, ExpectationArchival, ExpectationStatus};

/// One occurrence's Task overlay. Every field inherits when empty.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TaskOverlay {
    /// The occurrence's status; `None` reads as To Do.
    pub status: Option<String>,
    /// When it was completed, epoch milliseconds.
    pub resolved_at: Option<i64>,
    /// `archived` (deleted by hand, which archives) or `missed`.
    pub tombstone: Option<String>,
    /// Its own title.
    pub title: Option<String>,
    /// Its own Plan's start boundary scope.
    pub plan_start_id: Option<ScopeKey>,
    /// Its own Plan's end boundary scope.
    pub plan_end_id: Option<ScopeKey>,
    /// Whether the Plan above is its own — possibly none at all — rather than its Cycle Plan.
    pub plan_set: bool,
    /// Its own delegate's kind.
    pub delegate_kind: Option<String>,
    /// Its own delegate's Person.
    pub delegate_id: Option<RowId>,
    /// Whether the delegate above is its own, possibly nobody.
    pub delegate_set: bool,
    /// Its own Agentic flag.
    pub agentic: Option<bool>,
    /// Whether the Agentic flag above is its own, possibly Inherit.
    pub agentic_set: bool,
    /// Its own Asynchronous flag.
    pub asynchronous: Option<bool>,
    /// Its own Backlog state.
    pub archival: Option<String>,
    /// Its own privacy.
    pub is_private: Option<bool>,
    /// Its own sort position among its siblings.
    pub position: Option<i64>,
    /// Whether its block reasons are its own list rather than its template's.
    pub block_reasons_set: bool,
    /// Its own agentic brief priority, stored as its rank (0 for `MW` through 3 for `C`).
    pub brief_priority: Option<i64>,
    /// Whether the priority above is its own, possibly none.
    pub brief_priority_set: bool,
    /// Its own brief Spec; `Some("")` is overridden to empty.
    pub brief_spec: Option<String>,
    /// Its own brief Design.
    pub brief_design: Option<String>,
    /// Its own brief Acceptance criteria.
    pub brief_acceptance: Option<String>,
    /// Its own brief Notes.
    pub brief_notes: Option<String>,
    /// Its own explicit due's start boundary scope; with the end, `None` reads the due its
    /// Habit's clock derives.
    pub due_scope_start_id: Option<ScopeKey>,
    /// Its own explicit due's end boundary scope.
    pub due_scope_end_id: Option<ScopeKey>,
    /// Its own Compound flag; `None` reads its flow Task item's.
    pub compound: Option<bool>,
    /// Whether its wait template is its own — its `occurrence_async_templates` row, or with none,
    /// no template at all — rather than its flow Task item's.
    pub async_template_set: bool,
}

/// A [`TaskOverlay`] as its table holds it.
#[derive(sqlx::FromRow)]
pub(crate) struct TaskOverlayRow {
    status: Option<String>,
    resolved_at: Option<i64>,
    tombstone: Option<String>,
    title: Option<String>,
    plan_start_id: Option<DbScopeKey>,
    plan_end_id: Option<DbScopeKey>,
    plan_set: bool,
    delegate_kind: Option<String>,
    delegate_id: Option<RowId>,
    delegate_set: bool,
    agentic: Option<bool>,
    agentic_set: bool,
    asynchronous: Option<bool>,
    archival: Option<String>,
    is_private: Option<bool>,
    position: Option<i64>,
    block_reasons_set: bool,
    brief_priority: Option<i64>,
    brief_priority_set: bool,
    brief_spec: Option<String>,
    brief_design: Option<String>,
    brief_acceptance: Option<String>,
    brief_notes: Option<String>,
    due_scope_start_id: Option<DbScopeKey>,
    due_scope_end_id: Option<DbScopeKey>,
    compound: Option<bool>,
    async_template_set: bool,
}

impl From<TaskOverlayRow> for TaskOverlay {
    fn from(row: TaskOverlayRow) -> Self {
        Self {
            status: row.status,
            resolved_at: row.resolved_at,
            tombstone: row.tombstone,
            title: row.title,
            plan_start_id: row.plan_start_id.map(|key| key.0),
            plan_end_id: row.plan_end_id.map(|key| key.0),
            plan_set: row.plan_set,
            delegate_kind: row.delegate_kind,
            delegate_id: row.delegate_id,
            delegate_set: row.delegate_set,
            agentic: row.agentic,
            agentic_set: row.agentic_set,
            asynchronous: row.asynchronous,
            archival: row.archival,
            is_private: row.is_private,
            position: row.position,
            block_reasons_set: row.block_reasons_set,
            brief_priority: row.brief_priority,
            brief_priority_set: row.brief_priority_set,
            brief_spec: row.brief_spec,
            brief_design: row.brief_design,
            brief_acceptance: row.brief_acceptance,
            brief_notes: row.brief_notes,
            due_scope_start_id: row.due_scope_start_id.map(|key| key.0),
            due_scope_end_id: row.due_scope_end_id.map(|key| key.0),
            compound: row.compound,
            async_template_set: row.async_template_set,
        }
    }
}

impl TaskOverlay {
    /// Whether the row says nothing, so an occurrence reads exactly as its template draws it.
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// The occurrence's agentic brief: its template's, field by field, under whatever this overlay
    /// says of its own. `None` when neither says anything.
    pub fn brief_over(&self, template: Option<&AgenticBrief>) -> Option<AgenticBrief> {
        let says_anything = self.brief_priority_set
            || self.brief_spec.is_some()
            || self.brief_design.is_some()
            || self.brief_acceptance.is_some()
            || self.brief_notes.is_some();
        if template.is_none() && !says_anything {
            return None;
        }
        let base = template.cloned().unwrap_or_default();
        let own = |field: &Option<String>, inherited: String| field.clone().unwrap_or(inherited);
        Some(AgenticBrief {
            priority: if self.brief_priority_set {
                self.brief_priority
                    .and_then(crate::tasks::model::AgenticPriority::from_rank)
            } else {
                base.priority
            },
            spec: own(&self.brief_spec, base.spec),
            design: own(&self.brief_design, base.design),
            acceptance: own(&self.brief_acceptance, base.acceptance),
            notes: own(&self.brief_notes, base.notes),
        })
    }

    /// Records `brief` as the occurrence's own, keeping only the fields that differ from
    /// `template`; `None` goes back to reading the template's brief whole.
    pub fn set_brief(&mut self, brief: Option<&AgenticBrief>, template: Option<&AgenticBrief>) {
        let base = template.cloned().unwrap_or_default();
        let Some(brief) = brief else {
            self.brief_priority = None;
            self.brief_priority_set = false;
            self.brief_spec = None;
            self.brief_design = None;
            self.brief_acceptance = None;
            self.brief_notes = None;
            return;
        };
        let differs = |own: &String, inherited: &String| (own != inherited).then(|| own.clone());
        self.brief_priority_set = brief.priority != base.priority;
        self.brief_priority = if self.brief_priority_set {
            brief
                .priority
                .map(crate::tasks::model::AgenticPriority::rank)
        } else {
            None
        };
        self.brief_spec = differs(&brief.spec, &base.spec);
        self.brief_design = differs(&brief.design, &base.design);
        self.brief_acceptance = differs(&brief.acceptance, &base.acceptance);
        self.brief_notes = differs(&brief.notes, &base.notes);
    }
}

/// One occurrence's Goal overlay.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GoalOverlay {
    /// The occurrence's status; `None` reads as Active.
    pub status: Option<String>,
    /// When it was achieved, epoch milliseconds.
    pub resolved_at: Option<i64>,
    /// `archived` or `missed`.
    pub tombstone: Option<String>,
    /// Its own title.
    pub title: Option<String>,
    /// Its own privacy.
    pub is_private: Option<bool>,
    /// Its own sort position.
    pub position: Option<i64>,
    /// Whether its block reasons are its own list.
    pub block_reasons_set: bool,
}

/// A [`GoalOverlay`] as its table holds it.
#[derive(sqlx::FromRow)]
pub(crate) struct GoalOverlayRow {
    status: Option<String>,
    resolved_at: Option<i64>,
    tombstone: Option<String>,
    title: Option<String>,
    is_private: Option<bool>,
    position: Option<i64>,
    block_reasons_set: bool,
}

impl From<GoalOverlayRow> for GoalOverlay {
    fn from(row: GoalOverlayRow) -> Self {
        Self {
            status: row.status,
            resolved_at: row.resolved_at,
            tombstone: row.tombstone,
            title: row.title,
            is_private: row.is_private,
            position: row.position,
            block_reasons_set: row.block_reasons_set,
        }
    }
}

impl GoalOverlay {
    /// Whether the row says nothing.
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// One occurrence's Commitment overlay.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CommitmentOverlay {
    /// The recorded verdict (`kept`/`broken`); `None` is Unresolved.
    pub verdict: Option<String>,
    /// When the verdict was recorded, epoch milliseconds.
    pub resolved_at: Option<i64>,
    /// `archived` or `missed`.
    pub tombstone: Option<String>,
    /// Its own title.
    pub title: Option<String>,
    /// Its own privacy.
    pub is_private: Option<bool>,
    /// Its own sort position.
    pub position: Option<i64>,
}

/// A [`CommitmentOverlay`] as its table holds it.
#[derive(sqlx::FromRow)]
pub(crate) struct CommitmentOverlayRow {
    verdict: Option<String>,
    resolved_at: Option<i64>,
    tombstone: Option<String>,
    title: Option<String>,
    is_private: Option<bool>,
    position: Option<i64>,
}

impl From<CommitmentOverlayRow> for CommitmentOverlay {
    fn from(row: CommitmentOverlayRow) -> Self {
        Self {
            verdict: row.verdict,
            resolved_at: row.resolved_at,
            tombstone: row.tombstone,
            title: row.title,
            is_private: row.is_private,
            position: row.position,
        }
    }
}

impl CommitmentOverlay {
    /// Whether the row says nothing.
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// Every overlay a Habit's occurrences carry, keyed by canonical node key.
#[derive(Debug, Clone, Default)]
pub struct HabitOverlays {
    /// Task overlays.
    pub tasks: HashMap<String, TaskOverlay>,
    /// Goal overlays.
    pub goals: HashMap<String, GoalOverlay>,
    /// Commitment overlays.
    pub commitments: HashMap<String, CommitmentOverlay>,
    /// The Expectation templates Task occurrences carry of their own.
    pub async_templates: HashMap<String, AsyncTemplate>,
    /// Each wait item occurrence's Expectation overlay: its overrides and its own status.
    pub expectations: HashMap<String, super::wait_overlay::ExpectationOverlay>,
}

/// A Task overlay as read back, beside its canonical key.
#[derive(sqlx::FromRow)]
struct KeyedTask {
    node_key: String,
    #[sqlx(flatten)]
    overlay: TaskOverlayRow,
}

/// A Goal overlay as read back, beside its canonical key.
#[derive(sqlx::FromRow)]
struct KeyedGoal {
    node_key: String,
    #[sqlx(flatten)]
    overlay: GoalOverlayRow,
}

/// A Commitment overlay as read back, beside its canonical key.
#[derive(sqlx::FromRow)]
struct KeyedCommitment {
    node_key: String,
    #[sqlx(flatten)]
    overlay: CommitmentOverlayRow,
}

const TASK_COLUMNS: &str = "status, resolved_at, tombstone, title, plan_start_id, plan_end_id, \
     plan_set, delegate_kind, delegate_id, delegate_set, agentic, agentic_set, asynchronous, \
     archival, is_private, position, block_reasons_set, brief_priority, brief_priority_set, \
     brief_spec, brief_design, brief_acceptance, brief_notes, \
     due_scope_start_id, due_scope_end_id, compound, async_template_set";
const GOAL_COLUMNS: &str =
    "status, resolved_at, tombstone, title, is_private, position, block_reasons_set";
const COMMITMENT_COLUMNS: &str = "verdict, resolved_at, tombstone, title, is_private, position";

/// An occurrence's own Expectation template as stored, beside its node key.
#[derive(sqlx::FromRow)]
struct AsyncTemplateRow {
    node_key: String,
    title: String,
    time_scope_n: Option<i64>,
    time_scope_kind: Option<String>,
    check_every_n: Option<i64>,
    check_every_kind: Option<String>,
}

impl AsyncTemplateRow {
    fn into_template(self, tag_ids: Vec<RowId>) -> AsyncTemplate {
        let spec = |n: Option<i64>, kind: Option<String>| {
            Some(crate::tasks::model::DurationSpec { n: n?, kind: kind? })
        };
        AsyncTemplate {
            title: self.title,
            tag_ids,
            time_scope: spec(self.time_scope_n, self.time_scope_kind),
            check_every: spec(self.check_every_n, self.check_every_kind),
        }
    }
}

/// Reads and writes the overlays on one connection. Opens no transaction of its own.
pub struct OverlayOperator<'session> {
    pub(super) connection: &'session mut SqliteConnection,
}

impl<'session> OverlayOperator<'session> {
    /// Wraps a connection.
    pub(crate) fn new(connection: &'session mut SqliteConnection) -> Self {
        Self { connection }
    }

    /// Every overlay one Habit's occurrences carry.
    pub async fn for_habit(&mut self, flow_id: RowId) -> Result<HabitOverlays, sqlx::Error> {
        let tasks: Vec<KeyedTask> = sqlx::query_as(&format!(
            "SELECT node_key, {TASK_COLUMNS} FROM task_overlays WHERE flow_id = ?"
        ))
        .bind(flow_id)
        .fetch_all(&mut *self.connection)
        .await?;
        let goals: Vec<KeyedGoal> = sqlx::query_as(&format!(
            "SELECT node_key, {GOAL_COLUMNS} FROM goal_overlays WHERE flow_id = ?"
        ))
        .bind(flow_id)
        .fetch_all(&mut *self.connection)
        .await?;
        let commitments: Vec<KeyedCommitment> = sqlx::query_as(&format!(
            "SELECT node_key, {COMMITMENT_COLUMNS} FROM commitment_overlays WHERE flow_id = ?"
        ))
        .bind(flow_id)
        .fetch_all(&mut *self.connection)
        .await?;
        Ok(HabitOverlays {
            tasks: tasks
                .into_iter()
                .map(|row| (row.node_key, row.overlay.into()))
                .collect(),
            goals: goals
                .into_iter()
                .map(|row| (row.node_key, row.overlay.into()))
                .collect(),
            commitments: commitments
                .into_iter()
                .map(|row| (row.node_key, row.overlay.into()))
                .collect(),
            async_templates: self.async_templates_for_habit(flow_id).await?,
            expectations: self.wait_items_for_habit(flow_id).await?,
        })
    }

    /// The iterations of one Habit that carry an overlay — among the future iterations the virtual
    /// tables must still derive, so that an edit is never lost.
    pub async fn touched_iterations(
        &mut self,
        flow_id: RowId,
    ) -> Result<Vec<ScopeKey>, sqlx::Error> {
        let keys: Vec<DbScopeKey> = sqlx::query_scalar(
            "SELECT iteration_scope FROM task_overlays WHERE flow_id = ?1 AND origin = 'habit'
             UNION SELECT iteration_scope FROM goal_overlays WHERE flow_id = ?1
             UNION SELECT iteration_scope FROM commitment_overlays WHERE flow_id = ?1",
        )
        .bind(flow_id)
        .fetch_all(&mut *self.connection)
        .await?;
        let mut touched: Vec<ScopeKey> = keys.into_iter().map(ScopeKey::from).collect();
        // A wait item's occurrence keeps its overlay under its own node key.
        touched.extend(
            self.wait_items_for_habit(flow_id)
                .await?
                .keys()
                .filter_map(|key| OccurrenceKey::parse(key))
                .map(|key| key.iteration),
        );
        Ok(touched)
    }

    /// One occurrence's Task overlay, empty when it has none.
    pub async fn task(&mut self, key: &OccurrenceKey) -> Result<TaskOverlay, sqlx::Error> {
        Ok(sqlx::query_as::<_, TaskOverlayRow>(&format!(
            "SELECT {TASK_COLUMNS} FROM task_overlays WHERE node_key = ?"
        ))
        .bind(key.node_key())
        .fetch_optional(&mut *self.connection)
        .await?
        .map(TaskOverlay::from)
        .unwrap_or_default())
    }

    /// One occurrence's Goal overlay, empty when it has none.
    pub async fn goal(&mut self, key: &OccurrenceKey) -> Result<GoalOverlay, sqlx::Error> {
        Ok(sqlx::query_as::<_, GoalOverlayRow>(&format!(
            "SELECT {GOAL_COLUMNS} FROM goal_overlays WHERE node_key = ?"
        ))
        .bind(key.node_key())
        .fetch_optional(&mut *self.connection)
        .await?
        .map(GoalOverlay::from)
        .unwrap_or_default())
    }

    /// One occurrence's Commitment overlay, empty when it has none.
    pub async fn commitment(
        &mut self,
        key: &OccurrenceKey,
    ) -> Result<CommitmentOverlay, sqlx::Error> {
        Ok(sqlx::query_as::<_, CommitmentOverlayRow>(&format!(
            "SELECT {COMMITMENT_COLUMNS} FROM commitment_overlays WHERE node_key = ?"
        ))
        .bind(key.node_key())
        .fetch_optional(&mut *self.connection)
        .await?
        .map(CommitmentOverlay::from)
        .unwrap_or_default())
    }

    /// Replaces one occurrence's Task overlay; an empty one deletes the row.
    pub async fn put_task(
        &mut self,
        flow_id: RowId,
        key: &OccurrenceKey,
        overlay: &TaskOverlay,
    ) -> Result<(), sqlx::Error> {
        if overlay.is_empty() {
            sqlx::query("DELETE FROM task_overlays WHERE node_key = ?")
                .bind(key.node_key())
                .execute(&mut *self.connection)
                .await?;
            return Ok(());
        }
        sqlx::query(
            "INSERT INTO task_overlays
                (id, origin, flow_id, item_type, item_id, iteration_scope, cycle_id,
                 status, resolved_at, tombstone, title, plan_start_id, plan_end_id, plan_set,
                 delegate_kind, delegate_id, delegate_set, agentic, agentic_set, asynchronous,
                 archival, is_private, position, block_reasons_set,
                 brief_priority, brief_priority_set, brief_spec, brief_design, brief_acceptance,
                 brief_notes, due_scope_start_id, due_scope_end_id, compound, async_template_set)
             VALUES (?, 'habit', ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?,
                     ?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT(node_key) DO UPDATE SET
                status = excluded.status, resolved_at = excluded.resolved_at,
                tombstone = excluded.tombstone, title = excluded.title,
                plan_start_id = excluded.plan_start_id, plan_end_id = excluded.plan_end_id,
                plan_set = excluded.plan_set, delegate_kind = excluded.delegate_kind,
                delegate_id = excluded.delegate_id, delegate_set = excluded.delegate_set,
                agentic = excluded.agentic, agentic_set = excluded.agentic_set,
                asynchronous = excluded.asynchronous, archival = excluded.archival,
                is_private = excluded.is_private, position = excluded.position,
                block_reasons_set = excluded.block_reasons_set,
                brief_priority = excluded.brief_priority,
                brief_priority_set = excluded.brief_priority_set,
                brief_spec = excluded.brief_spec, brief_design = excluded.brief_design,
                brief_acceptance = excluded.brief_acceptance, brief_notes = excluded.brief_notes,
                due_scope_start_id = excluded.due_scope_start_id,
                due_scope_end_id = excluded.due_scope_end_id,
                compound = excluded.compound,
                async_template_set = excluded.async_template_set",
        )
        .bind(new_row_id())
        .bind(flow_id)
        .bind(key.item.item_type.as_str())
        .bind(key.item.item_id)
        .bind(DbScopeKey(key.iteration))
        .bind(key.cycle)
        .bind(&overlay.status)
        .bind(overlay.resolved_at)
        .bind(&overlay.tombstone)
        .bind(&overlay.title)
        .bind(overlay.plan_start_id.map(DbScopeKey))
        .bind(overlay.plan_end_id.map(DbScopeKey))
        .bind(overlay.plan_set)
        .bind(&overlay.delegate_kind)
        .bind(overlay.delegate_id)
        .bind(overlay.delegate_set)
        .bind(overlay.agentic)
        .bind(overlay.agentic_set)
        .bind(overlay.asynchronous)
        .bind(&overlay.archival)
        .bind(overlay.is_private)
        .bind(overlay.position)
        .bind(overlay.block_reasons_set)
        .bind(overlay.brief_priority)
        .bind(overlay.brief_priority_set)
        .bind(&overlay.brief_spec)
        .bind(&overlay.brief_design)
        .bind(&overlay.brief_acceptance)
        .bind(&overlay.brief_notes)
        .bind(overlay.due_scope_start_id.map(DbScopeKey))
        .bind(overlay.due_scope_end_id.map(DbScopeKey))
        .bind(overlay.compound)
        .bind(overlay.async_template_set)
        .execute(&mut *self.connection)
        .await?;
        Ok(())
    }

    /// Every Task overlay, by node key — what [`Self::task`] reads one occurrence at a time, for
    /// a whole board.
    pub async fn task_overlays(&mut self) -> Result<HashMap<String, TaskOverlay>, sqlx::Error> {
        let rows: Vec<KeyedTask> = sqlx::query_as(&format!(
            "SELECT node_key, {TASK_COLUMNS} FROM task_overlays"
        ))
        .fetch_all(&mut *self.connection)
        .await?;
        Ok(rows
            .into_iter()
            .map(|row| (row.node_key, row.overlay.into()))
            .collect())
    }

    /// Every wait check task's overlay, by node key.
    pub async fn check_tasks(&mut self) -> Result<HashMap<String, TaskOverlay>, sqlx::Error> {
        let rows: Vec<KeyedTask> = sqlx::query_as(&format!(
            "SELECT node_key, {TASK_COLUMNS} FROM task_overlays WHERE origin = 'check'"
        ))
        .fetch_all(&mut *self.connection)
        .await?;
        Ok(rows
            .into_iter()
            .map(|row| (row.node_key, row.overlay.into()))
            .collect())
    }

    /// One check task's overlay, empty when it has none.
    pub async fn check_task(&mut self, key: &CheckKey) -> Result<TaskOverlay, sqlx::Error> {
        Ok(sqlx::query_as::<_, TaskOverlayRow>(&format!(
            "SELECT {TASK_COLUMNS} FROM task_overlays WHERE node_key = ?"
        ))
        .bind(key.node_key())
        .fetch_optional(&mut *self.connection)
        .await?
        .map(TaskOverlay::from)
        .unwrap_or_default())
    }

    /// Replaces one check task's overlay; an empty one deletes the row. A check task is drawn
    /// from nothing but its wait, so everything but its own state is empty until it says otherwise.
    pub async fn put_check_task(
        &mut self,
        key: &CheckKey,
        overlay: &TaskOverlay,
    ) -> Result<(), sqlx::Error> {
        sqlx::query("DELETE FROM task_overlays WHERE node_key = ?")
            .bind(key.node_key())
            .execute(&mut *self.connection)
            .await?;
        if overlay.is_empty() {
            return Ok(());
        }
        sqlx::query(
            "INSERT INTO task_overlays
                (id, origin, wait_key, due_at,
                 status, resolved_at, tombstone, title, plan_start_id, plan_end_id, plan_set,
                 delegate_kind, delegate_id, delegate_set, agentic, agentic_set, asynchronous,
                 archival, is_private, position, block_reasons_set,
                 brief_priority, brief_priority_set, brief_spec, brief_design, brief_acceptance,
                 brief_notes)
             VALUES (?, 'check', ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?,
                     ?, ?, ?, ?)",
        )
        .bind(new_row_id())
        .bind(key.wait_key())
        .bind(crate::tasks::waits::instant_column(key.due_at))
        .bind(&overlay.status)
        .bind(overlay.resolved_at)
        .bind(&overlay.tombstone)
        .bind(&overlay.title)
        .bind(overlay.plan_start_id.map(DbScopeKey))
        .bind(overlay.plan_end_id.map(DbScopeKey))
        .bind(overlay.plan_set)
        .bind(&overlay.delegate_kind)
        .bind(overlay.delegate_id)
        .bind(overlay.delegate_set)
        .bind(overlay.agentic)
        .bind(overlay.agentic_set)
        .bind(overlay.asynchronous)
        .bind(&overlay.archival)
        .bind(overlay.is_private)
        .bind(overlay.position)
        .bind(overlay.block_reasons_set)
        .bind(overlay.brief_priority)
        .bind(overlay.brief_priority_set)
        .bind(&overlay.brief_spec)
        .bind(&overlay.brief_design)
        .bind(&overlay.brief_acceptance)
        .bind(&overlay.brief_notes)
        .execute(&mut *self.connection)
        .await?;
        Ok(())
    }

    /// Replaces one occurrence's Goal overlay; an empty one deletes the row.
    pub async fn put_goal(
        &mut self,
        flow_id: RowId,
        key: &OccurrenceKey,
        overlay: &GoalOverlay,
    ) -> Result<(), sqlx::Error> {
        if overlay.is_empty() {
            sqlx::query("DELETE FROM goal_overlays WHERE node_key = ?")
                .bind(key.node_key())
                .execute(&mut *self.connection)
                .await?;
            return Ok(());
        }
        sqlx::query(
            "INSERT INTO goal_overlays
                (id, flow_id, item_type, item_id, iteration_scope, cycle_id, status, resolved_at,
                 tombstone, title, is_private, position, block_reasons_set)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT(node_key) DO UPDATE SET
                status = excluded.status, resolved_at = excluded.resolved_at,
                tombstone = excluded.tombstone, title = excluded.title,
                is_private = excluded.is_private, position = excluded.position,
                block_reasons_set = excluded.block_reasons_set",
        )
        .bind(new_row_id())
        .bind(flow_id)
        .bind(key.item.item_type.as_str())
        .bind(key.item.item_id)
        .bind(DbScopeKey(key.iteration))
        .bind(key.cycle)
        .bind(&overlay.status)
        .bind(overlay.resolved_at)
        .bind(&overlay.tombstone)
        .bind(&overlay.title)
        .bind(overlay.is_private)
        .bind(overlay.position)
        .bind(overlay.block_reasons_set)
        .execute(&mut *self.connection)
        .await?;
        Ok(())
    }

    /// Replaces one occurrence's Commitment overlay; an empty one deletes the row.
    pub async fn put_commitment(
        &mut self,
        flow_id: RowId,
        key: &OccurrenceKey,
        overlay: &CommitmentOverlay,
    ) -> Result<(), sqlx::Error> {
        if overlay.is_empty() {
            sqlx::query("DELETE FROM commitment_overlays WHERE node_key = ?")
                .bind(key.node_key())
                .execute(&mut *self.connection)
                .await?;
            return Ok(());
        }
        sqlx::query(
            "INSERT INTO commitment_overlays
                (id, flow_id, item_type, item_id, iteration_scope, cycle_id, verdict, resolved_at,
                 tombstone, title, is_private, position)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT(node_key) DO UPDATE SET
                verdict = excluded.verdict, resolved_at = excluded.resolved_at,
                tombstone = excluded.tombstone, title = excluded.title,
                is_private = excluded.is_private, position = excluded.position",
        )
        .bind(new_row_id())
        .bind(flow_id)
        .bind(key.item.item_type.as_str())
        .bind(key.item.item_id)
        .bind(DbScopeKey(key.iteration))
        .bind(key.cycle)
        .bind(&overlay.verdict)
        .bind(overlay.resolved_at)
        .bind(&overlay.tombstone)
        .bind(&overlay.title)
        .bind(overlay.is_private)
        .bind(overlay.position)
        .execute(&mut *self.connection)
        .await?;
        Ok(())
    }

    /// Every Expectation template one Habit's occurrences carry of their own, by node key.
    pub async fn async_templates_for_habit(
        &mut self,
        flow_id: RowId,
    ) -> Result<HashMap<String, AsyncTemplate>, sqlx::Error> {
        let rows: Vec<AsyncTemplateRow> = sqlx::query_as(
            "SELECT node_key, title, time_scope_n, time_scope_kind, check_every_n, check_every_kind
             FROM occurrence_async_templates WHERE flow_id = ?",
        )
        .bind(flow_id)
        .fetch_all(&mut *self.connection)
        .await?;
        let mut templates = HashMap::with_capacity(rows.len());
        for row in rows {
            let tag_ids = self.async_template_tags(&row.node_key).await?;
            templates.insert(row.node_key.clone(), row.into_template(tag_ids));
        }
        Ok(templates)
    }

    /// One occurrence's own Expectation template, if it has one.
    pub async fn async_template(
        &mut self,
        node_key: &str,
    ) -> Result<Option<AsyncTemplate>, sqlx::Error> {
        let Some(row) = sqlx::query_as::<_, AsyncTemplateRow>(
            "SELECT node_key, title, time_scope_n, time_scope_kind, check_every_n, check_every_kind
             FROM occurrence_async_templates WHERE node_key = ?",
        )
        .bind(node_key)
        .fetch_optional(&mut *self.connection)
        .await?
        else {
            return Ok(None);
        };
        let tag_ids = self.async_template_tags(node_key).await?;
        Ok(Some(row.into_template(tag_ids)))
    }

    async fn async_template_tags(&mut self, node_key: &str) -> Result<Vec<RowId>, sqlx::Error> {
        sqlx::query_scalar(
            "SELECT tag_id FROM tags_on_occurrence_async_templates WHERE node_key = ? ORDER BY tag_id",
        )
        .bind(node_key)
        .fetch_all(&mut *self.connection)
        .await
    }

    /// Replaces one occurrence's own Expectation template, or removes it for `None`.
    pub async fn put_async_template(
        &mut self,
        flow_id: RowId,
        node_key: &str,
        template: Option<&AsyncTemplate>,
    ) -> Result<(), sqlx::Error> {
        if self.async_template(node_key).await?.as_ref() == template {
            return Ok(());
        }
        sqlx::query("DELETE FROM occurrence_async_templates WHERE node_key = ?")
            .bind(node_key)
            .execute(&mut *self.connection)
            .await?;
        let Some(template) = template else {
            return Ok(());
        };
        let columns = |spec: &Option<crate::tasks::model::DurationSpec>| match spec {
            Some(spec) => (Some(spec.n), Some(spec.kind.clone())),
            None => (None, None),
        };
        let (scope_n, scope_kind) = columns(&template.time_scope);
        let (every_n, every_kind) = columns(&template.check_every);
        sqlx::query(
            "INSERT INTO occurrence_async_templates
                (node_key, flow_id, title, time_scope_n, time_scope_kind, check_every_n,
                 check_every_kind)
             VALUES (?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(node_key)
        .bind(flow_id)
        .bind(&template.title)
        .bind(scope_n)
        .bind(scope_kind)
        .bind(every_n)
        .bind(every_kind)
        .execute(&mut *self.connection)
        .await?;
        for tag_id in &template.tag_ids {
            sqlx::query(
                "INSERT OR IGNORE INTO tags_on_occurrence_async_templates (node_key, tag_id)
                 VALUES (?, ?)",
            )
            .bind(node_key)
            .bind(tag_id)
            .execute(&mut *self.connection)
            .await?;
        }
        Ok(())
    }

    /// The status and archive of every wait a Habit occurrence spawned, by the occurrence's node
    /// key — what [`Self::spawned_wait_state`] reads one occurrence at a time, for a whole board.
    pub async fn spawned_wait_states(
        &mut self,
    ) -> Result<HashMap<String, (ExpectationStatus, ExpectationArchival)>, sqlx::Error> {
        let rows: Vec<(String, String, String)> =
            sqlx::query_as("SELECT node_key, status, archival FROM occurrence_spawned_waits")
                .fetch_all(&mut *self.connection)
                .await?;
        Ok(rows
            .into_iter()
            .map(|(node_key, status, archival)| {
                (
                    node_key,
                    (
                        ExpectationStatus::from_db(&status).unwrap_or_default(),
                        ExpectationArchival::from_db(&archival).unwrap_or_default(),
                    ),
                )
            })
            .collect())
    }

    /// The status and archive of the wait one occurrence spawned; pending and live until changed.
    pub async fn spawned_wait_state(
        &mut self,
        node_key: &str,
    ) -> Result<(ExpectationStatus, ExpectationArchival), sqlx::Error> {
        let row: Option<(String, String)> = sqlx::query_as(
            "SELECT status, archival FROM occurrence_spawned_waits WHERE node_key = ?",
        )
        .bind(node_key)
        .fetch_optional(&mut *self.connection)
        .await?;
        Ok(row.map_or_else(Default::default, |(status, archival)| {
            (
                ExpectationStatus::from_db(&status).unwrap_or_default(),
                ExpectationArchival::from_db(&archival).unwrap_or_default(),
            )
        }))
    }

    /// Writes the status and archive of the wait one occurrence spawned.
    pub async fn put_spawned_wait_state(
        &mut self,
        flow_id: RowId,
        node_key: &str,
        status: ExpectationStatus,
        archival: ExpectationArchival,
    ) -> Result<(), sqlx::Error> {
        sqlx::query(
            "INSERT INTO occurrence_spawned_waits (node_key, flow_id, status, archival, released_at)
             VALUES (?, ?, ?, ?, CASE WHEN ? = 'released' THEN ? END)
             ON CONFLICT (node_key) DO UPDATE SET status = excluded.status,
                archival = excluded.archival,
                released_at = CASE WHEN excluded.status = 'released'
                                   THEN CASE WHEN occurrence_spawned_waits.status = 'released'
                                             THEN occurrence_spawned_waits.released_at
                                             ELSE excluded.released_at END
                                   ELSE NULL END",
        )
        .bind(node_key)
        .bind(flow_id)
        .bind(status.as_str())
        .bind(archival.as_str())
        .bind(status.as_str())
        .bind(crate::tasks::waits::instant_column(
            crate::tasks::expectations::now(),
        ))
        .execute(&mut *self.connection)
        .await?;
        Ok(())
    }

    /// Deletes every overlay and relation one Habit's occurrences carry — delete-and-regenerate.
    pub async fn clear_habit(&mut self, flow_id: RowId) -> Result<(), sqlx::Error> {
        for table in [
            "task_overlays",
            "goal_overlays",
            "commitment_overlays",
            "derived_tags",
            "derived_block_reasons",
            "derived_dependencies",
            "occurrence_async_templates",
            "occurrence_spawned_waits",
            "expectation_overlays",
        ] {
            sqlx::query(&format!("DELETE FROM {table} WHERE flow_id = ?"))
                .bind(flow_id)
                .execute(&mut *self.connection)
                .await?;
        }
        Ok(())
    }

    /// Every wait item occurrence's Expectation overlay in one Habit, by node key.
    pub async fn wait_items_for_habit(
        &mut self,
        flow_id: RowId,
    ) -> Result<HashMap<String, super::wait_overlay::ExpectationOverlay>, sqlx::Error> {
        Ok(self
            .expectations_where(flow_id, "flow_expectation:%")
            .await?
            .into_iter()
            .collect())
    }

    /// Deletes every overlay drawn from one template item — the item itself is going.
    pub async fn clear_item(&mut self, item_type: &str, item_id: RowId) -> Result<(), sqlx::Error> {
        for table in ["task_overlays", "goal_overlays", "commitment_overlays"] {
            sqlx::query(&format!(
                "DELETE FROM {table} WHERE item_type = ? AND item_id = ?"
            ))
            .bind(item_type)
            .bind(item_id)
            .execute(&mut *self.connection)
            .await?;
        }
        let prefix = format!("{item_type}:{item_id}:%");
        for (table, column) in [
            ("derived_tags", "node_key"),
            ("derived_block_reasons", "node_key"),
            ("derived_dependencies", "dependent_key"),
            ("derived_dependencies", "target_key"),
            ("occurrence_async_templates", "node_key"),
            ("occurrence_spawned_waits", "node_key"),
            ("expectation_overlays", "occurrence_key"),
            ("expectation_overlays", "node_key"),
            ("wait_checks", "wait_key"),
        ] {
            sqlx::query(&format!("DELETE FROM {table} WHERE {column} LIKE ?"))
                .bind(&prefix)
                .execute(&mut *self.connection)
                .await?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
