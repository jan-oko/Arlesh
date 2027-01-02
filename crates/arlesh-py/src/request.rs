//! The operation table: every database call Python can make, as one tagged request.
//!
//! Each arm is what the matching Tauri command does — open a session, call the domain, commit —
//! and nothing more: the compositions with a guard or several writes live in the core
//! (`nodes::composite`, `tasks::gestures`, `mindmap::board`), so both hosts run the same ones.
//!
//! Every write runs in a transaction ([`SessionFactory::begin`]), even a single statement: that is
//! where a non-desktop client stamps its name over the journal's context, and a pooled write has
//! no transaction to hide the stamp in.

use arlesh_core::nodes::id::{parse_row_id, RowId};
use arlesh_core::nodes::new_id::with_seed;
use std::path::Path;

use arlesh_core::{
    access::{
        self,
        model::{McpAccessCatalogue, NodeKey, NodeTable},
    },
    agents::{self, model::AgentAction},
    database::session::{Db, SessionFactory, Transactional},
    domains::model::{CreateDomainRequest, DomainId, DomainSubtype, UpdateDomainRequest},
    duplicate::{duplicate_subtree, DuplicableKind, DuplicatedSubtree},
    error::{AppError, WireError, WireErrorKind},
    flows::{
        self,
        cycles::Reconcile,
        model::{
            CreateFlowItemRequest, CreateFlowRequest, FlowCycleInput, FlowId, FlowItemType,
            SetRecurrenceRequest, StartFlowRequest, TargetRef, UpdateFlowItemRequest,
            UpdateFlowRequest,
        },
    },
    infos::model::{CreateInfoRequest, InfoId, UpdateInfoRequest},
    mindmap,
    nodes::{
        self, composite,
        gestures::{steps::StepEntry, GestureName, GestureNode},
        id::NodeId,
        write,
    },
    push::{self, model::ActRequest},
    saved_tabs::{self, CreateSavedTabRequest, MoveSavedTabRequest, UpdateSavedTabRequest},
    tasks::{
        self,
        answer_drafts::{DraftRequest, SendRequest},
        gestures,
        model::{
            CommitmentId, CreateCommitmentRequest, CreateExpectationRequest, CreateGoalRequest,
            CreateTaskRequest, Dependency, DescendantPlans, ExpectationId, GoalId, TaskId,
            TimeScope, UpdateCommitmentRequest, UpdateExpectationRequest, UpdateGoalRequest,
            UpdateSpawnedWaitRequest, UpdateTaskRequest,
        },
        rules::gestures::{StatusStep, VerdictPress},
    },
};
use chrono::{NaiveDate, NaiveDateTime};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use arlesh_core::undo::stacks::UndoStacks;

use crate::errors::{Failure, Raised};

/// One database call: a JSON object whose `op` names the operation and whose other fields are its
/// arguments.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(tag = "op", rename_all = "snake_case")]
pub(crate) enum Request {
    // ---- Reads ------------------------------------------------------------------------------
    /// The whole board, derived at `now` (default: the local wall clock), with the Agentic Tasks of
    /// the agents at capacity blocked.
    Board {
        /// The instant the board is derived at.
        #[serde(default)]
        now: Option<NaiveDateTime>,
        /// Leave out every object member that is `null`, for a caller that sends the answer on
        /// as JSON (`GET /board`) rather than reading it into the Python models, which require
        /// their nullable fields to be present.
        #[serde(default)]
        without_nulls: bool,
    },
    /// One stored Task, with what blocks it.
    GetTask {
        /// The Task's row id.
        #[schemars(with = "String")]
        id: RowId,
    },
    /// One stored Goal.
    GetGoal {
        /// The Goal's row id.
        #[schemars(with = "String")]
        id: RowId,
    },
    /// One stored Commitment.
    GetCommitment {
        /// The Commitment's row id.
        #[schemars(with = "String")]
        id: RowId,
    },
    /// One Aspect, Domain, Project or Tag.
    GetDomain {
        /// Its row id.
        #[schemars(with = "String")]
        id: RowId,
    },
    /// One Info.
    GetInfo {
        /// Its row id.
        #[schemars(with = "String")]
        id: RowId,
    },
    /// One Flow or Habit template.
    GetFlow {
        /// Its row id.
        #[schemars(with = "String")]
        id: RowId,
    },
    /// What a Task depends on.
    TaskDependencies {
        /// The Task, stored or derived.
        id: NodeId,
    },
    /// When a Task was done, if it is.
    TaskDoneAt {
        /// The Task, stored or derived.
        id: NodeId,
    },

    // ---- Tasks ------------------------------------------------------------------------------
    /// Creates a Task.
    CreateTask {
        /// What to create.
        request: CreateTaskRequest,
    },
    /// Updates a Task, stored or derived — and moves it, when the request names a parent.
    UpdateTask {
        /// The Task.
        id: NodeId,
        /// What to change.
        request: UpdateTaskRequest,
        /// Completing a Habit occurrence over unfinished children asks first unless this is set.
        #[serde(default)]
        confirmed: bool,
        /// What becomes of the Tasks below whose own Plan the new Plan would leave outside:
        /// clamped, or cleared to inherit. Without it such a write is refused.
        #[serde(default)]
        descendant_plans: Option<DescendantPlans>,
    },
    /// The Tasks below a Task whose own Plan `plan` would leave outside, with what clamping would
    /// give each — before narrowing or moving a Plan.
    PlanContainmentConflicts {
        /// The Task whose Plan would change.
        id: NodeId,
        /// The Plan it would get.
        #[serde(default)]
        plan: Option<TimeScope>,
    },
    /// Deletes a Task and its subtree.
    DeleteTask {
        /// The Task.
        id: NodeId,
    },
    /// One step of the status cycle, or `Alt+Enter`.
    StepTaskStatus {
        /// The Task.
        id: NodeId,
        /// Which gesture.
        step: StatusStep,
        /// As for [`Request::UpdateTask`].
        #[serde(default)]
        confirmed: bool,
    },
    /// Flips a Task between Agentic and not.
    ToggleTaskAgentic {
        /// The Task.
        id: NodeId,
    },
    /// Makes a Task depend on a Task, Goal or wait.
    AddTaskDependency {
        /// The dependent Task.
        task_id: NodeId,
        /// What it comes after.
        dependency: Dependency,
    },
    /// Removes one of a Task's dependencies.
    RemoveTaskDependency {
        /// The dependent Task.
        task_id: NodeId,
        /// The dependency to remove.
        dependency: Dependency,
    },
    /// Corrects when a done Task was done.
    SetTaskDoneAt {
        /// The Task.
        id: NodeId,
        /// When it was done.
        at: NaiveDateTime,
    },
    /// Copies a Task and its subtree under a new parent.
    DuplicateTask {
        /// The Task to copy.
        #[schemars(with = "String")]
        id: RowId,
        /// The new parent's kind.
        target_type: String,
        /// The new parent's row id.
        #[schemars(with = "String")]
        target_id: RowId,
        /// Where among the new parent's children.
        position: i64,
    },

    // ---- Goals ------------------------------------------------------------------------------
    /// Creates a Goal.
    CreateGoal {
        /// What to create.
        request: CreateGoalRequest,
    },
    /// Updates a Goal — and moves it, when the request names a parent.
    UpdateGoal {
        /// The Goal.
        id: NodeId,
        /// What to change.
        request: UpdateGoalRequest,
        /// Achieving a Goal over unfinished children asks first unless this is set.
        #[serde(default)]
        confirmed: bool,
    },
    /// Deletes a Goal and its subtree.
    DeleteGoal {
        /// The Goal.
        id: NodeId,
    },
    /// Copies a Goal and its subtree under a new parent.
    DuplicateGoal {
        /// The Goal to copy.
        #[schemars(with = "String")]
        id: RowId,
        /// The new parent's kind.
        target_type: String,
        /// The new parent's row id.
        #[schemars(with = "String")]
        target_id: RowId,
        /// Where among the new parent's children.
        position: i64,
    },

    // ---- Commitments ------------------------------------------------------------------------
    /// Creates a Commitment.
    CreateCommitment {
        /// What to create.
        request: CreateCommitmentRequest,
    },
    /// Updates a Commitment — and moves it, when the request names a parent.
    UpdateCommitment {
        /// The Commitment.
        id: NodeId,
        /// What to change.
        request: UpdateCommitmentRequest,
    },
    /// Deletes a Commitment.
    DeleteCommitment {
        /// The Commitment.
        id: NodeId,
    },
    /// A press of a verdict control.
    PressCommitmentVerdict {
        /// The Commitment.
        id: NodeId,
        /// Which control.
        press: VerdictPress,
    },

    // ---- Waits ------------------------------------------------------------------------------
    /// Creates a wait.
    CreateWait {
        /// What to create.
        request: CreateExpectationRequest,
    },
    /// Updates a wait — and moves it, when the request names a parent.
    UpdateWait {
        /// The wait, stored or derived.
        id: NodeId,
        /// What to change.
        request: UpdateExpectationRequest,
    },
    /// Deletes a stored wait. A derived one goes with its Task.
    DeleteWait {
        /// The wait.
        id: NodeId,
    },
    /// Marks a stored wait's check done.
    CompleteWaitCheck {
        /// The wait's row id.
        #[schemars(with = "String")]
        id: RowId,
    },
    /// Reopens a stored wait's check, due again at `due_at`.
    ReopenWaitCheck {
        /// The wait's row id.
        #[schemars(with = "String")]
        id: RowId,
        /// When the check is due again.
        due_at: NaiveDateTime,
    },
    /// Updates the wait an Asynchronous Task spawned.
    UpdateSpawnedWait {
        /// The Task that spawned it.
        #[schemars(with = "String")]
        task_id: RowId,
        /// What to change.
        request: UpdateSpawnedWaitRequest,
    },
    /// Marks a spawned wait's check done.
    CompleteSpawnedWaitCheck {
        /// The Task that spawned it.
        #[schemars(with = "String")]
        task_id: RowId,
    },
    /// Reopens a spawned wait's check, due again at `due_at`.
    ReopenSpawnedWaitCheck {
        /// The Task that spawned it.
        #[schemars(with = "String")]
        task_id: RowId,
        /// When the check is due again.
        due_at: NaiveDateTime,
    },
    /// Stages an answer to an open question or review: saves the draft, the last save winning.
    SaveAnswerDraft {
        /// The wait, stored or derived.
        wait_id: NodeId,
        /// The answer, or a review's verdict and note.
        request: DraftRequest,
    },
    /// Unstages a wait: deletes its draft, if it has one.
    ClearAnswerDraft {
        /// The wait.
        wait_id: NodeId,
    },
    /// Sends every staged answer on the board: releases the waits, in one write.
    SendAnswerDrafts {
        /// The waits the caller's screen showed as staged.
        request: SendRequest,
    },

    // ---- Tags and block reasons -------------------------------------------------------------
    /// Puts a Tag on a node, or takes it off.
    SetTag {
        /// The node's kind: `task`, `goal`, `commitment` or `expectation`.
        kind: String,
        /// The node.
        id: NodeId,
        /// The Tag's row id.
        #[schemars(with = "String")]
        tag_id: RowId,
        /// On (`true`) or off.
        present: bool,
    },
    /// Replaces a Task's or Goal's explicit block reasons.
    SetBlockReasons {
        /// The owner's kind: `task` or `goal`.
        owner_type: String,
        /// The owner.
        owner_id: NodeId,
        /// The reasons, in order.
        reasons: Vec<String>,
    },

    // ---- Infos ------------------------------------------------------------------------------
    /// Creates an Info.
    CreateInfo {
        /// What to create.
        request: CreateInfoRequest,
    },
    /// Updates an Info — and moves it, when the request names a parent.
    UpdateInfo {
        /// The Info's row id.
        #[schemars(with = "String")]
        id: RowId,
        /// What to change.
        request: UpdateInfoRequest,
    },
    /// Deletes an Info.
    DeleteInfo {
        /// The Info's row id.
        #[schemars(with = "String")]
        id: RowId,
    },
    /// Copies an Info and its subtree under a new parent.
    DuplicateInfo {
        /// The Info to copy.
        #[schemars(with = "String")]
        id: RowId,
        /// The new parent's kind.
        target_type: String,
        /// The new parent's row id.
        #[schemars(with = "String")]
        target_id: RowId,
        /// Where among the new parent's children.
        position: i64,
    },

    // ---- Domains and Projects ---------------------------------------------------------------
    /// Lists Aspects, Domains, Projects and Tags, or one subtype of them.
    ListDomains {
        /// Only this subtype.
        #[serde(default)]
        subtype: Option<DomainSubtype>,
    },
    /// Creates a Domain, Project or Tag.
    CreateDomain {
        /// What to create.
        request: CreateDomainRequest,
    },
    /// Updates a Domain, Project or Tag — and moves it, when the request names a parent.
    UpdateDomain {
        /// Its row id.
        #[schemars(with = "String")]
        id: RowId,
        /// What to change.
        request: UpdateDomainRequest,
    },
    /// Deletes a Domain, Project or Tag.
    DeleteDomain {
        /// Its row id.
        #[schemars(with = "String")]
        id: RowId,
    },
    /// Copies a Domain or Project and its subtree under a new parent.
    DuplicateDomain {
        /// The one to copy.
        #[schemars(with = "String")]
        id: RowId,
        /// The new parent's row id.
        #[schemars(with = "String")]
        target_id: RowId,
        /// Where among the new parent's children.
        position: i64,
    },

    // ---- Flows and Habits -------------------------------------------------------------------
    /// Creates a Flow.
    CreateFlow {
        /// What to create.
        request: CreateFlowRequest,
    },
    /// Updates a Flow — and moves it, when the request names a parent.
    UpdateFlow {
        /// The Flow's row id.
        #[schemars(with = "String")]
        id: RowId,
        /// What to change.
        request: UpdateFlowRequest,
    },
    /// Deletes a Flow and its items.
    DeleteFlow {
        /// The Flow's row id.
        #[schemars(with = "String")]
        id: RowId,
    },
    /// Creates a Goal item in a Flow.
    CreateFlowGoal {
        /// What to create.
        request: CreateFlowItemRequest,
    },
    /// Creates a Task item in a Flow.
    CreateFlowTask {
        /// What to create.
        request: CreateFlowItemRequest,
    },
    /// Creates a Commitment item in a Flow.
    CreateFlowCommitment {
        /// What to create.
        request: CreateFlowItemRequest,
    },
    /// Creates a wait item in a Flow.
    CreateFlowWait {
        /// What to create.
        request: CreateFlowItemRequest,
    },
    /// Updates a Flow's Commitment item.
    UpdateFlowCommitment {
        /// The item's row id.
        #[schemars(with = "String")]
        id: RowId,
        /// What to change.
        request: UpdateFlowItemRequest,
    },
    /// Updates a Flow's wait item.
    UpdateFlowWait {
        /// The item's row id.
        #[schemars(with = "String")]
        id: RowId,
        /// What to change.
        request: UpdateFlowItemRequest,
    },
    /// Updates a Flow's Goal item.
    UpdateFlowGoal {
        /// The item's row id.
        #[schemars(with = "String")]
        id: RowId,
        /// What to change.
        request: UpdateFlowItemRequest,
    },
    /// Updates a Flow's Task item.
    UpdateFlowTask {
        /// The item's row id.
        #[schemars(with = "String")]
        id: RowId,
        /// What to change.
        request: UpdateFlowItemRequest,
    },
    /// Deletes a Flow item.
    DeleteFlowItem {
        /// Goal or Task item.
        item_type: FlowItemType,
        /// The item's row id.
        #[schemars(with = "String")]
        id: RowId,
    },
    /// Sets a Flow item's cycles. Orphaning what Habit iterations recorded asks first, unless
    /// `reconcile` says how.
    SetFlowItemCycles {
        /// The Flow.
        #[schemars(with = "String")]
        flow_id: RowId,
        /// Goal or Task item.
        item_type: FlowItemType,
        /// The item's row id.
        #[schemars(with = "String")]
        item_id: RowId,
        /// The cycles.
        cycles: Vec<FlowCycleInput>,
        /// How to reconcile iterations the change would orphan.
        #[serde(default)]
        reconcile: Option<Reconcile>,
        /// The instant a fork is taken at.
        #[serde(default)]
        now: Option<NaiveDateTime>,
    },
    /// Makes one Flow item depend on another.
    AddFlowDependency {
        /// The Flow.
        #[schemars(with = "String")]
        flow_id: RowId,
        /// The dependent item's kind.
        dependent_type: FlowItemType,
        /// The dependent item's row id.
        #[schemars(with = "String")]
        dependent_id: RowId,
        /// The prerequisite's kind.
        depends_on_type: FlowItemType,
        /// The prerequisite's row id.
        #[schemars(with = "String")]
        depends_on_id: RowId,
    },
    /// Removes a dependency between Flow items.
    RemoveFlowDependency {
        /// The dependent item's kind.
        dependent_type: FlowItemType,
        /// The dependent item's row id.
        #[schemars(with = "String")]
        dependent_id: RowId,
        /// The prerequisite's kind.
        depends_on_type: FlowItemType,
        /// The prerequisite's row id.
        #[schemars(with = "String")]
        depends_on_id: RowId,
    },
    /// Starts a Flow: copies it into a real subtree under a target.
    StartFlow {
        /// The Flow's row id.
        #[schemars(with = "String")]
        flow_id: RowId,
        /// Where, and when.
        request: StartFlowRequest,
    },
    /// Makes a Flow a Habit, or changes its Recurrence.
    SetFlowRecurrence {
        /// The Flow's row id.
        #[schemars(with = "String")]
        flow_id: RowId,
        /// The Recurrence.
        request: SetRecurrenceRequest,
    },
    /// Takes a Habit's Recurrence away, making it a plain Flow.
    DeleteFlowRecurrence {
        /// The Flow's row id.
        #[schemars(with = "String")]
        flow_id: RowId,
    },
    /// Drops every edit made to a Habit's occurrences (its overlays).
    ClearHabitModifications {
        /// The Habit's row id.
        #[schemars(with = "String")]
        flow_id: RowId,
    },
    /// Archives a Habit and forks a fresh copy of it, as editing its template from now on does.
    ForkFlow {
        /// The Habit's row id.
        #[schemars(with = "String")]
        flow_id: RowId,
        /// The instant the fork is taken at (default: the local wall clock).
        #[serde(default)]
        now: Option<NaiveDateTime>,
    },
    /// Copies a Flow under a new parent.
    DuplicateFlow {
        /// The Flow's row id.
        #[schemars(with = "String")]
        flow_id: RowId,
        /// The new parent's kind.
        parent_type: String,
        /// The new parent's row id.
        #[schemars(with = "String")]
        parent_id: RowId,
        /// Where among the new parent's children.
        position: i64,
    },
    /// Copies a Flow item under a new parent in its Flow.
    DuplicateFlowItem {
        /// Goal or Task item.
        item_type: FlowItemType,
        /// The item's row id.
        #[schemars(with = "String")]
        item_id: RowId,
        /// The new parent's kind.
        parent_type: String,
        /// The new parent's row id.
        #[schemars(with = "String")]
        parent_id: RowId,
        /// Where among the new parent's children.
        position: i64,
    },
    /// Turns a Task or Goal subtree into a Flow.
    ConvertToFlow {
        /// The root's kind.
        node_type: String,
        /// The root's row id.
        #[schemars(with = "String")]
        node_id: RowId,
        /// Keep the subtree's dependencies as the Flow's.
        keep_dependencies: bool,
        /// Keep its Time Scopes, relative to the root's.
        map_scopes: bool,
    },

    // ---- Reads the app's Client mode needs (Task 9f0) -------------------------------------
    /// Every Task — stored rows and every Habit occurrence — derived at `now`.
    ListTasks {
        /// The instant the board is derived at (default: the local wall clock).
        #[serde(default)]
        now: Option<NaiveDateTime>,
    },
    /// Every Goal, derived at `now`.
    ListGoals {
        /// The instant the board is derived at (default: the local wall clock).
        #[serde(default)]
        now: Option<NaiveDateTime>,
    },
    /// Every Commitment, derived at `now`.
    ListCommitments {
        /// The instant the board is derived at (default: the local wall clock).
        #[serde(default)]
        now: Option<NaiveDateTime>,
    },
    /// Every wait, derived at `now`.
    ListWaits {
        /// The instant the board is derived at (default: the local wall clock).
        #[serde(default)]
        now: Option<NaiveDateTime>,
    },
    /// Every node's derived lifecycle, at `now`.
    ScopeLifecycles {
        /// The instant the board is derived at (default: the local wall clock).
        #[serde(default)]
        now: Option<NaiveDateTime>,
    },
    /// Every dependency edge between Tasks, Goals and waits.
    ListAllTaskDependencies {
        /// The instant the board is derived at (default: the local wall clock).
        #[serde(default)]
        now: Option<NaiveDateTime>,
    },
    /// What a Task may be made to depend on: what the quick dependency picker offers.
    DependencyCandidates {
        /// The Task, stored or derived.
        id: NodeId,
        /// The instant the board is derived at (default: the local wall clock).
        #[serde(default)]
        now: Option<NaiveDateTime>,
    },
    /// The descendants of a node a candidate Time Scope would leave outside it.
    ScopeContainmentConflicts {
        /// The node's kind.
        node_type: String,
        /// Its row id.
        #[schemars(with = "String")]
        node_id: RowId,
        /// The Time Scope it would get.
        time_scope: TimeScope,
    },
    /// The items a move would leave outside their new ancestors' Time Scope, and the scope to
    /// clamp them to.
    ReparentConflicts {
        /// The moving node's kind.
        node_type: String,
        /// Its row id.
        #[schemars(with = "String")]
        node_id: RowId,
        /// The new parent's kind.
        new_parent_type: String,
        /// The new parent's row id.
        #[schemars(with = "String")]
        new_parent_id: RowId,
    },
    /// Every Info.
    ListInfos,
    /// Every Flow and Habit template.
    ListFlows,
    /// One Flow's Goal items.
    ListFlowGoals {
        /// The Flow's row id.
        #[schemars(with = "String")]
        flow_id: RowId,
    },
    /// One Flow's Task items.
    ListFlowTasks {
        /// The Flow's row id.
        #[schemars(with = "String")]
        flow_id: RowId,
    },
    /// Every Flow's Goal items.
    ListAllFlowGoals,
    /// Every Flow's Task items.
    ListAllFlowTasks,
    /// Every Flow item's cycles.
    ListAllFlowCycles,
    /// Every dependency between Flow items.
    ListAllFlowDependencies,
    /// A Habit's recurrence, if it has one.
    GetFlowRecurrence {
        /// The Flow's row id.
        #[schemars(with = "String")]
        flow_id: RowId,
    },
    /// How many of a Habit's occurrences are complete.
    HabitCompletionCount {
        /// The Flow's row id.
        #[schemars(with = "String")]
        flow_id: RowId,
    },
    /// Which Flow, if any, each node was started from.
    FlowOrigins {
        /// The nodes.
        nodes: Vec<TargetRef>,
    },
    /// Every node a started Flow produced.
    ListFlowInstanceNodes,
    /// Which of `candidates` a Flow of the given duration may be started under.
    ScopeValidFlowTargets {
        /// The duration's count of units, with `duration_kind`.
        #[serde(default)]
        duration_n: Option<i64>,
        /// The duration's unit, with `duration_n`.
        #[serde(default)]
        duration_kind: Option<String>,
        /// The day the window is anchored on.
        #[serde(default)]
        anchor_date: Option<NaiveDate>,
        /// The targets to check.
        candidates: Vec<TargetRef>,
    },
    /// Every stored and derived block reason.
    ListAllBlockReasons,
    /// The MCP roots, every node that could be one, and which may be added now.
    McpAccessCatalogue,
    /// Every stored node the MCP can see, with the root it is seen through.
    ListMcpAccess,
    /// Makes one stored node an MCP root.
    AddMcpRoot {
        /// The node's table.
        node_kind: NodeTable,
        /// Its row id.
        #[schemars(with = "String")]
        node_id: RowId,
    },
    /// Stops one node being an MCP root.
    RemoveMcpRoot {
        /// The node's table.
        node_kind: NodeTable,
        /// Its row id.
        #[schemars(with = "String")]
        node_id: RowId,
    },
    /// Saves a tab, or answers with the one already saved under its id.
    CreateSavedTab {
        /// What to save.
        request: CreateSavedTabRequest,
    },
    /// Replaces a saved tab's name, place and setup, unless it changed since the caller read it.
    UpdateSavedTab {
        /// The saved tab.
        #[schemars(with = "String")]
        id: RowId,
        /// What it is to hold, and what the caller expects to overwrite.
        request: UpdateSavedTabRequest,
    },
    /// Deletes a saved tab, if there is one.
    DeleteSavedTab {
        /// The saved tab.
        #[schemars(with = "String")]
        id: RowId,
    },
    /// Moves a saved tab in the list.
    MoveSavedTab {
        /// The saved tab.
        #[schemars(with = "String")]
        id: RowId,
        /// The rows it was dropped between.
        request: MoveSavedTabRequest,
    },
    /// Every Agent and account, with where each Claim stands and why an agent is at capacity.
    ListAgents,
    /// A one-time PIN to give an agent, so it can attach.
    IssueAgentPin,
    /// Changes an Agent by hand.
    ApplyAgentAction {
        /// The Agent.
        id: i64,
        /// What to do.
        action: AgentAction,
    },
    /// Locks or unlocks a whole account by hand.
    SetAgentAccountLocked {
        /// The account's label.
        label: String,
        /// Whether the lock is on.
        locked: bool,
    },
    /// Presses a button of a phone notification: one checked write (`docs/spec/notifications.md`,
    /// *Buttons*).
    ActPush {
        /// The press.
        request: ActRequest,
        /// The instant it is checked at; the server's clock when absent.
        now: Option<NaiveDateTime>,
    },
    /// **Undo** on a notification's result: takes back the step a press named, while nothing it
    /// wrote has changed since.
    UndoPress {
        /// The step.
        step: String,
    },
    /// Deletes every node in `nodes`, all or nothing: the multi-node delete gesture.
    DeleteNodes {
        /// The nodes, in the order they are deleted.
        nodes: Vec<GestureNode>,
    },
    /// Runs a gesture operation: its listed writes, in order, as one Gesture.
    RunGesture {
        /// Which gesture.
        name: GestureName,
        /// Its writes.
        steps: Vec<StepEntry>,
    },
    /// Reverses this client's most recent Gesture; `null` when its Undo Stack is empty.
    Undo,
    /// Reapplies this client's most recently undone Gesture; `null` when its Redo Stack is empty.
    Redo,
    /// What this client's next undo and redo would be.
    UndoStatus,
}

impl Request {
    /// Whether the request writes. A read-only database refuses these before opening a session.
    fn writes(&self) -> bool {
        !matches!(
            self,
            Self::Board { .. }
                | Self::GetTask { .. }
                | Self::GetGoal { .. }
                | Self::GetCommitment { .. }
                | Self::GetDomain { .. }
                | Self::GetInfo { .. }
                | Self::GetFlow { .. }
                | Self::TaskDependencies { .. }
                | Self::TaskDoneAt { .. }
                | Self::PlanContainmentConflicts { .. }
                | Self::ListDomains { .. }
                | Self::ListTasks { .. }
                | Self::ListGoals { .. }
                | Self::ListCommitments { .. }
                | Self::ListWaits { .. }
                | Self::ScopeLifecycles { .. }
                | Self::ListAllTaskDependencies { .. }
                | Self::DependencyCandidates { .. }
                | Self::ScopeContainmentConflicts { .. }
                | Self::ReparentConflicts { .. }
                | Self::ListInfos
                | Self::ListFlows
                | Self::ListFlowGoals { .. }
                | Self::ListFlowTasks { .. }
                | Self::ListAllFlowGoals
                | Self::ListAllFlowTasks
                | Self::ListAllFlowCycles
                | Self::ListAllFlowDependencies
                | Self::GetFlowRecurrence { .. }
                | Self::HabitCompletionCount { .. }
                | Self::FlowOrigins { .. }
                | Self::ListFlowInstanceNodes
                | Self::ScopeValidFlowTargets { .. }
                | Self::ListAllBlockReasons
                | Self::McpAccessCatalogue
                | Self::ListMcpAccess
                | Self::ListAgents
                | Self::UndoStatus
        )
    }
}

/// Reads `request` as a [`Request`], runs it, and answers its result as JSON.
///
/// **Every write is one Gesture** of the open's client: it is opened before the write and closed
/// after it, so it reaches that client's Undo Stack as one step (`POST /undo`). A gesture that
/// issues several commands on the desktop is one request here — one of the gesture operations —
/// so it is one step too. The open, the write and the close run under the file's write lock
/// ([`crate::shared::Shared::writes`]), so no other client's write can land inside this Gesture.
/// An agent's write through the MCP still can, as it can in the app; it is journaled as source
/// `mcp` and stays off every stack. Undo and redo are writes that open no Gesture: a replay is
/// never journaled.
pub(crate) async fn run(
    factory: &SessionFactory,
    path: &Path,
    stacks: &UndoStacks,
    request: &str,
) -> Result<String, Raised> {
    let (request, seed) = parse_envelope(request)?;
    match seed {
        Some(seed) => with_seed(seed, run_request(factory, path, stacks, request)).await,
        None => run_request(factory, path, stacks, request).await,
    }
}

/// Splits the call envelope into the request and the seed it may carry (`seed`, the
/// `X-Arlesh-Request-Id` the client sent). A seed that is not a UUID is ignored: it only decides
/// which ids a write mints, and an unseeded write is always correct.
fn parse_envelope(envelope: &str) -> Result<(Request, Option<RowId>), Failure> {
    let unreadable = |error: serde_json::Error| {
        Failure::new(
            WireErrorKind::InvalidRequest,
            format!("unreadable request: {error}"),
        )
    };
    let mut value: serde_json::Value = serde_json::from_str(envelope).map_err(unreadable)?;
    let seed = value
        .as_object_mut()
        .and_then(|fields| fields.remove("seed"))
        .and_then(|seed| seed.as_str().and_then(|text| parse_row_id(text).ok()));
    let request = serde_json::from_value(value).map_err(unreadable)?;
    Ok((request, seed))
}

/// Runs the parsed `request`; [`run`] wraps it in the call's seed.
async fn run_request(
    factory: &SessionFactory,
    path: &Path,
    stacks: &UndoStacks,
    request: Request,
) -> Result<String, Raised> {
    if request.writes() && factory.is_read_only() {
        return Err(Failure::new(
            WireErrorKind::InvalidRequest,
            "this database was opened read-only",
        )
        .with_details(serde_json::json!({ "reason": "read_only" }))
        .into());
    }
    if !request.writes() {
        return Ok(Box::pin(dispatch(factory, stacks, request))
            .await?
            .to_string());
    }
    let shared = crate::shared::for_database(path);
    let _writing = shared.writes.lock().await;
    let answer = match request {
        Request::Undo | Request::Redo | Request::UndoPress { .. } => {
            Box::pin(dispatch(factory, stacks, request)).await
        }
        // Boxed: `dispatch`'s future is as large as its largest arm, and held inline inside
        // another future it overflowed a runtime worker's stack on the deeper writes.
        request => {
            let write = Box::pin(dispatch(factory, stacks, request));
            as_gesture(factory, stacks, write).await
        }
    }?;
    // Committed: every device showing the board has to hear about it (`GET /events/changes`).
    shared.changes.bump(arlesh_core::board::WriteOrigin::User);
    Ok(answer.to_string())
}

/// Runs `write` as one Gesture of the factory's client, putting it on `stacks` when it wrote
/// something that client can undo. A write that fails wrote nothing, and its Gesture closes empty.
async fn as_gesture(
    factory: &SessionFactory,
    stacks: &UndoStacks,
    write: impl std::future::Future<Output = Result<Value, WireError>>,
) -> Result<Value, WireError> {
    let mut db = factory.connect().await.wired()?;
    db.undo().open_gesture().await.wired()?;
    drop(db);
    let answer = write.await;
    arlesh_core::undo::close_gesture(factory, stacks)
        .await
        .wired()?;
    answer
}

/// Converts a domain result's error to its wire form.
trait Wired<T> {
    /// The result, its error in wire form.
    fn wired(self) -> Result<T, WireError>;
}

impl<T, E: Into<AppError>> Wired<T> for Result<T, E> {
    fn wired(self) -> Result<T, WireError> {
        self.map_err(WireError::from_error)
    }
}

/// `value` as JSON.
fn json(value: impl Serialize) -> Result<Value, WireError> {
    serde_json::to_value(value).map_err(|error| WireError::internal(error.to_string()))
}

/// `value` with every object member that is `null` left out, so an absent value is absent on the
/// wire as it is in the models that read it (a `null` for a `bool` or a `Vec` is a failure to the
/// core, where a missing field is its default). Array items stay, so positions hold.
pub(crate) fn without_nulls(value: Value) -> Value {
    match value {
        Value::Object(members) => Value::Object(
            members
                .into_iter()
                .filter(|(_, member)| !member.is_null())
                .map(|(name, member)| (name, without_nulls(member)))
                .collect(),
        ),
        Value::Array(items) => Value::Array(items.into_iter().map(without_nulls).collect()),
        other => other,
    }
}

/// Runs `operation` in one transaction, committing it when it succeeds, and answers its result.
async fn transaction<T: Serialize>(
    factory: &SessionFactory,
    operation: impl AsyncFnOnce(&mut Db<Transactional>) -> Result<T, WireError>,
) -> Result<Value, WireError> {
    let mut db = factory.begin().await.wired()?;
    let result = operation(&mut db).await?;
    db.commit().await.wired()?;
    json(result)
}

/// The local wall clock, as every write the app makes reads it.
pub(crate) fn now() -> NaiveDateTime {
    arlesh_core::clock::now()
}

/// Runs one request.
async fn dispatch(
    factory: &SessionFactory,
    stacks: &UndoStacks,
    request: Request,
) -> Result<Value, WireError> {
    match request {
        Request::Board {
            now: at,
            without_nulls: bare,
        } => {
            let at = at.unwrap_or_else(now);
            transaction(factory, async |db| mindmap::current(db, at).await.wired())
                .await
                .map(|board| if bare { without_nulls(board) } else { board })
        }
        Request::GetTask { id } => {
            transaction(factory, async |db| {
                tasks::get_task_with_blockers(db, TaskId(id)).await.wired()
            })
            .await
        }
        Request::GetGoal { id } => {
            transaction(factory, async |db| db.goals().get(GoalId(id)).await.wired()).await
        }
        Request::GetCommitment { id } => {
            transaction(factory, async |db| {
                db.commitments().get(CommitmentId(id)).await.wired()
            })
            .await
        }
        Request::GetDomain { id } => {
            transaction(factory, async |db| {
                db.domains().get(DomainId(id)).await.wired()
            })
            .await
        }
        Request::GetInfo { id } => {
            transaction(factory, async |db| db.infos().get(InfoId(id)).await.wired()).await
        }
        Request::GetFlow { id } => {
            transaction(factory, async |db| db.flows().get(FlowId(id)).await.wired()).await
        }
        Request::TaskDependencies { id } => {
            transaction(factory, async |db| {
                write::dependencies_of(db, &id, now()).await.wired()
            })
            .await
        }
        Request::TaskDoneAt { id } => {
            transaction(factory, async |db| {
                write::done_at(db, &id, now()).await.wired()
            })
            .await
        }
        Request::ListDomains { subtype } => {
            transaction(factory, async |db| db.domains().list(subtype).await.wired()).await
        }

        Request::CreateTask { request } => {
            transaction(factory, async |db| {
                write::create_task(db, request, now()).await.wired()
            })
            .await
        }
        Request::UpdateTask {
            id,
            request,
            confirmed,
            descendant_plans,
        } => {
            transaction(factory, async |db| {
                composite::update_task_confirmed(
                    db,
                    &id,
                    request,
                    confirmed,
                    descendant_plans,
                    now(),
                )
                .await
            })
            .await
        }
        Request::PlanContainmentConflicts { id, plan } => {
            transaction(factory, async |db| {
                composite::plan_containment_conflicts(db, &id, plan.as_ref(), now()).await
            })
            .await
        }
        Request::DeleteTask { id } => {
            transaction(factory, async |db| {
                write::delete(db, "task", &id, now()).await.wired()
            })
            .await
        }
        Request::StepTaskStatus {
            id,
            step,
            confirmed,
        } => {
            transaction(factory, async |db| {
                gestures::step_status(db, &id, step, confirmed, now()).await
            })
            .await
        }
        Request::ToggleTaskAgentic { id } => {
            transaction(factory, async |db| {
                gestures::toggle_agentic(db, &id, now()).await
            })
            .await
        }
        Request::AddTaskDependency {
            task_id,
            dependency,
        } => {
            transaction(factory, async |db| {
                write::add_dependency(db, &task_id, dependency, now())
                    .await
                    .wired()
            })
            .await
        }
        Request::RemoveTaskDependency {
            task_id,
            dependency,
        } => {
            transaction(factory, async |db| {
                write::remove_dependency(db, &task_id, dependency, now())
                    .await
                    .wired()
            })
            .await
        }
        Request::SetTaskDoneAt { id, at } => {
            transaction(factory, async |db| {
                write::set_done_at(db, &id, at, now()).await.wired()
            })
            .await
        }
        Request::DuplicateTask {
            id,
            target_type,
            target_id,
            position,
        } => {
            transaction(factory, async |db| {
                let copy = duplicate_subtree(
                    db,
                    DuplicableKind::Task,
                    id,
                    &target_type,
                    target_id,
                    position,
                )
                .await
                .wired()?;
                Ok(DuplicatedSubtree {
                    copy: db.tasks().get(TaskId(copy.root_id)).await.wired()?,
                    left_behind: copy.left_behind,
                })
            })
            .await
        }

        Request::CreateGoal { request } => {
            transaction(factory, async |db| {
                write::create_goal(db, request, now()).await.wired()
            })
            .await
        }
        Request::UpdateGoal {
            id,
            request,
            confirmed,
        } => {
            transaction(factory, async |db| {
                composite::update_goal_confirmed(db, &id, request, confirmed, now()).await
            })
            .await
        }
        Request::DeleteGoal { id } => {
            transaction(factory, async |db| {
                write::delete(db, "goal", &id, now()).await.wired()
            })
            .await
        }
        Request::DuplicateGoal {
            id,
            target_type,
            target_id,
            position,
        } => {
            transaction(factory, async |db| {
                let copy = duplicate_subtree(
                    db,
                    DuplicableKind::Goal,
                    id,
                    &target_type,
                    target_id,
                    position,
                )
                .await
                .wired()?;
                Ok(DuplicatedSubtree {
                    copy: db.goals().get(GoalId(copy.root_id)).await.wired()?,
                    left_behind: copy.left_behind,
                })
            })
            .await
        }

        Request::CreateCommitment { request } => {
            transaction(factory, async |db| {
                write::create_commitment(db, request, now()).await.wired()
            })
            .await
        }
        Request::UpdateCommitment { id, request } => {
            transaction(factory, async |db| {
                write::update_commitment(db, &id, request, now())
                    .await
                    .wired()
            })
            .await
        }
        Request::DeleteCommitment { id } => {
            transaction(factory, async |db| {
                write::delete(db, "commitment", &id, now()).await.wired()
            })
            .await
        }
        Request::PressCommitmentVerdict { id, press } => {
            transaction(factory, async |db| {
                gestures::press_verdict(db, &id, press, now()).await
            })
            .await
        }

        Request::CreateWait { request } => {
            transaction(factory, async |db| {
                write::create_expectation(db, request, now()).await.wired()
            })
            .await
        }
        Request::UpdateWait { id, request } => {
            transaction(factory, async |db| {
                write::update_expectation(db, &id, request, now())
                    .await
                    .wired()
            })
            .await
        }
        Request::DeleteWait { id } => {
            transaction(factory, async |db| {
                composite::delete_wait(db, &id, now()).await
            })
            .await
        }
        Request::CompleteWaitCheck { id } => {
            transaction(factory, async |db| {
                tasks::complete_expectation_check(db, ExpectationId(id), tasks::expectations::now())
                    .await
                    .wired()
            })
            .await
        }
        Request::ReopenWaitCheck { id, due_at } => {
            transaction(factory, async |db| {
                tasks::reopen_expectation_check(db, ExpectationId(id), due_at)
                    .await
                    .wired()
            })
            .await
        }
        Request::UpdateSpawnedWait { task_id, request } => {
            transaction(factory, async |db| {
                tasks::waits::update_spawned_wait(db, TaskId(task_id), request)
                    .await
                    .wired()
            })
            .await
        }
        Request::CompleteSpawnedWaitCheck { task_id } => {
            transaction(factory, async |db| {
                tasks::waits::complete_spawned_check(
                    db,
                    TaskId(task_id),
                    tasks::expectations::now(),
                )
                .await
                .wired()
            })
            .await
        }
        Request::ReopenSpawnedWaitCheck { task_id, due_at } => {
            transaction(factory, async |db| {
                tasks::waits::reopen_spawned_check(db, TaskId(task_id), due_at)
                    .await
                    .wired()
            })
            .await
        }

        Request::SaveAnswerDraft { wait_id, request } => {
            transaction(factory, async |db| {
                tasks::answer_drafts::save_draft(db, &wait_id, request, now())
                    .await
                    .wired()
            })
            .await
        }
        Request::ClearAnswerDraft { wait_id } => {
            transaction(factory, async |db| {
                tasks::answer_drafts::clear_draft(db, &wait_id)
                    .await
                    .wired()
            })
            .await
        }
        Request::SendAnswerDrafts { request } => {
            transaction(factory, async |db| {
                tasks::answer_drafts::send_drafts(db, request, now())
                    .await
                    .wired()
            })
            .await
        }

        Request::SetTag {
            kind,
            id,
            tag_id,
            present,
        } => {
            transaction(factory, async |db| {
                write::set_tag(db, &kind, &id, tag_id, present, now())
                    .await
                    .wired()
            })
            .await
        }
        Request::SetBlockReasons {
            owner_type,
            owner_id,
            reasons,
        } => {
            transaction(factory, async |db| {
                write::set_block_reasons(db, &owner_type, &owner_id, &reasons, now())
                    .await
                    .wired()
            })
            .await
        }

        Request::CreateInfo { request } => {
            transaction(factory, async |db| {
                write::create_info(db, request, now()).await.wired()
            })
            .await
        }
        Request::UpdateInfo { id, request } => {
            transaction(factory, async |db| {
                write::update_info(db, id, request, now()).await.wired()
            })
            .await
        }
        Request::DeleteInfo { id } => {
            transaction(factory, async |db| composite::delete_info(db, id).await).await
        }
        Request::DuplicateInfo {
            id,
            target_type,
            target_id,
            position,
        } => {
            transaction(factory, async |db| {
                let copy = duplicate_subtree(
                    db,
                    DuplicableKind::Info,
                    id,
                    &target_type,
                    target_id,
                    position,
                )
                .await
                .wired()?;
                Ok(DuplicatedSubtree {
                    copy: db.infos().get(InfoId(copy.root_id)).await.wired()?,
                    left_behind: copy.left_behind,
                })
            })
            .await
        }

        Request::CreateDomain { request } => {
            transaction(factory, async |db| {
                db.domains().create(request).await.wired()
            })
            .await
        }
        Request::UpdateDomain { id, request } => {
            transaction(factory, async |db| {
                db.domains().update(DomainId(id), request).await.wired()
            })
            .await
        }
        Request::DeleteDomain { id } => {
            transaction(factory, async |db| {
                arlesh_core::domains::delete_subtree(db, DomainId(id))
                    .await
                    .wired()
            })
            .await
        }
        Request::DuplicateDomain {
            id,
            target_id,
            position,
        } => {
            transaction(factory, async |db| {
                let copy =
                    duplicate_subtree(db, DuplicableKind::Domain, id, "", target_id, position)
                        .await
                        .wired()?;
                Ok(DuplicatedSubtree {
                    copy: db.domains().get(DomainId(copy.root_id)).await.wired()?,
                    left_behind: copy.left_behind,
                })
            })
            .await
        }

        Request::CreateFlow { request } => {
            transaction(factory, async |db| db.flows().create(request).await.wired()).await
        }
        Request::UpdateFlow { id, request } => {
            transaction(factory, async |db| {
                composite::update_flow_checked(db, FlowId(id), request, now()).await
            })
            .await
        }
        Request::DeleteFlow { id } => {
            transaction(factory, async |db| {
                flows::delete_flow(db, FlowId(id)).await.wired()
            })
            .await
        }
        Request::CreateFlowGoal { request } => {
            transaction(factory, async |db| {
                db.flows().create_goal(request).await.wired()
            })
            .await
        }
        Request::CreateFlowTask { request } => {
            transaction(factory, async |db| {
                db.flows().create_task(request).await.wired()
            })
            .await
        }
        Request::UpdateFlowGoal { id, request } => {
            transaction(factory, async |db| {
                flows::update_flow_goal(db, id, request).await.wired()
            })
            .await
        }
        Request::UpdateFlowTask { id, request } => {
            transaction(factory, async |db| {
                flows::update_flow_task(db, id, request).await.wired()
            })
            .await
        }
        Request::CreateFlowCommitment { request } => {
            transaction(factory, async |db| {
                db.flows().create_commitment_item(request).await.wired()
            })
            .await
        }
        Request::CreateFlowWait { request } => {
            transaction(factory, async |db| {
                db.flows().create_expectation_item(request).await.wired()
            })
            .await
        }
        Request::UpdateFlowCommitment { id, request } => {
            transaction(factory, async |db| {
                flows::update_flow_commitment(db, id, request).await.wired()
            })
            .await
        }
        Request::UpdateFlowWait { id, request } => {
            transaction(factory, async |db| {
                flows::update_flow_expectation(db, id, request)
                    .await
                    .wired()
            })
            .await
        }
        Request::DeleteFlowItem { item_type, id } => {
            transaction(factory, async |db| {
                db.flows().delete_item(item_type, id).await.wired()
            })
            .await
        }
        Request::SetFlowItemCycles {
            flow_id,
            item_type,
            item_id,
            cycles,
            reconcile,
            now: at,
        } => {
            transaction(factory, async |db| {
                composite::set_item_cycles_confirmed(
                    db,
                    FlowId(flow_id),
                    item_type,
                    item_id,
                    &cycles,
                    reconcile,
                    at,
                    now(),
                )
                .await
            })
            .await
        }
        Request::AddFlowDependency {
            flow_id,
            dependent_type,
            dependent_id,
            depends_on_type,
            depends_on_id,
        } => {
            transaction(factory, async |db| {
                db.flows()
                    .add_dependency(
                        flow_id,
                        dependent_type,
                        dependent_id,
                        depends_on_type,
                        depends_on_id,
                    )
                    .await
                    .wired()
            })
            .await
        }
        Request::RemoveFlowDependency {
            dependent_type,
            dependent_id,
            depends_on_type,
            depends_on_id,
        } => {
            transaction(factory, async |db| {
                db.flows()
                    .remove_dependency(dependent_type, dependent_id, depends_on_type, depends_on_id)
                    .await
                    .wired()
            })
            .await
        }
        Request::StartFlow { flow_id, request } => {
            transaction(factory, async |db| {
                flows::start(db, FlowId(flow_id), request).await.wired()
            })
            .await
        }
        Request::SetFlowRecurrence { flow_id, request } => {
            transaction(factory, async |db| {
                composite::set_flow_recurrence_checked(db, FlowId(flow_id), request, now()).await
            })
            .await
        }
        Request::DeleteFlowRecurrence { flow_id } => {
            transaction(factory, async |db| {
                db.flows().delete_recurrence(FlowId(flow_id)).await.wired()
            })
            .await
        }
        Request::ClearHabitModifications { flow_id } => {
            transaction(factory, async |db| {
                db.flows()
                    .clear_habit_modifications(FlowId(flow_id))
                    .await
                    .wired()
            })
            .await
        }
        Request::ForkFlow { flow_id, now: at } => {
            let at = at.unwrap_or_else(now);
            transaction(factory, async |db| {
                flows::archive_and_fork(db, FlowId(flow_id), at)
                    .await
                    .wired()
            })
            .await
        }
        Request::DuplicateFlow {
            flow_id,
            parent_type,
            parent_id,
            position,
        } => {
            transaction(factory, async |db| {
                flows::duplicate_flow(db, FlowId(flow_id), &parent_type, parent_id, position)
                    .await
                    .wired()
            })
            .await
        }
        Request::DuplicateFlowItem {
            item_type,
            item_id,
            parent_type,
            parent_id,
            position,
        } => {
            transaction(factory, async |db| {
                flows::duplicate_flow_item(
                    db,
                    item_type,
                    item_id,
                    &parent_type,
                    parent_id,
                    position,
                )
                .await
                .wired()
            })
            .await
        }
        Request::ConvertToFlow {
            node_type,
            node_id,
            keep_dependencies,
            map_scopes,
        } => {
            transaction(factory, async |db| {
                flows::convert_to_flow(db, &node_type, node_id, keep_dependencies, map_scopes)
                    .await
                    .wired()
            })
            .await
        }
        Request::ListTasks { now: at } => {
            let at = at.unwrap_or_else(now);
            transaction(factory, async |db| {
                Ok(mindmap::load(db, at).await.wired()?.tasks)
            })
            .await
        }
        Request::ListGoals { now: at } => {
            let at = at.unwrap_or_else(now);
            transaction(factory, async |db| {
                Ok(mindmap::load(db, at).await.wired()?.goals)
            })
            .await
        }
        Request::ListCommitments { now: at } => {
            let at = at.unwrap_or_else(now);
            transaction(factory, async |db| {
                Ok(mindmap::load(db, at).await.wired()?.commitments)
            })
            .await
        }
        Request::ListWaits { now: at } => {
            let at = at.unwrap_or_else(now);
            transaction(factory, async |db| {
                Ok(mindmap::load(db, at).await.wired()?.expectations)
            })
            .await
        }
        Request::ScopeLifecycles { now: at } => {
            let at = at.unwrap_or_else(now);
            transaction(factory, async |db| {
                Ok(mindmap::load(db, at).await.wired()?.lifecycles)
            })
            .await
        }
        Request::ListAllTaskDependencies { now: at } => {
            let at = at.unwrap_or_else(now);
            transaction(factory, async |db| {
                write::all_dependencies(db, at).await.wired()
            })
            .await
        }
        Request::DependencyCandidates { id, now: at } => {
            let at = at.unwrap_or_else(now);
            transaction(factory, async |db| {
                let load = mindmap::load(db, at).await.wired()?;
                Ok(tasks::rules::dependencies::candidates(
                    &id,
                    &load.tasks,
                    &load.goals,
                    &load.expectations,
                    &load.task_dependencies,
                ))
            })
            .await
        }
        Request::ScopeContainmentConflicts {
            node_type,
            node_id,
            time_scope,
        } => {
            transaction(factory, async |db| {
                tasks::conflicts_for_new_time_scope(db, &node_type, node_id, &time_scope)
                    .await
                    .wired()
            })
            .await
        }
        Request::ReparentConflicts {
            node_type,
            node_id,
            new_parent_type,
            new_parent_id,
        } => {
            transaction(factory, async |db| {
                tasks::reparent_conflicts(db, &node_type, node_id, &new_parent_type, new_parent_id)
                    .await
                    .wired()
            })
            .await
        }
        Request::ListInfos => {
            transaction(factory, async |db| db.infos().list().await.wired()).await
        }
        Request::ListFlows => {
            transaction(factory, async |db| db.flows().list().await.wired()).await
        }
        Request::ListFlowGoals { flow_id } => {
            transaction(factory, async |db| {
                db.flows().list_goals(FlowId(flow_id)).await.wired()
            })
            .await
        }
        Request::ListFlowTasks { flow_id } => {
            transaction(factory, async |db| {
                db.flows().list_tasks(FlowId(flow_id)).await.wired()
            })
            .await
        }
        Request::ListAllFlowGoals => {
            transaction(factory, async |db| {
                db.flows().list_all_goals().await.wired()
            })
            .await
        }
        Request::ListAllFlowTasks => {
            transaction(factory, async |db| {
                db.flows().list_all_tasks().await.wired()
            })
            .await
        }
        Request::ListAllFlowCycles => {
            transaction(factory, async |db| {
                db.flows().list_all_cycles().await.wired()
            })
            .await
        }
        Request::ListAllFlowDependencies => {
            transaction(factory, async |db| {
                db.flows().list_all_dependencies().await.wired()
            })
            .await
        }
        Request::GetFlowRecurrence { flow_id } => {
            transaction(factory, async |db| {
                db.flows().get_recurrence(FlowId(flow_id)).await.wired()
            })
            .await
        }
        Request::HabitCompletionCount { flow_id } => {
            transaction(factory, async |db| {
                db.flows()
                    .habit_completion_count(FlowId(flow_id))
                    .await
                    .wired()
            })
            .await
        }
        Request::FlowOrigins { nodes } => {
            transaction(factory, async |db| db.flows().origins(nodes).await.wired()).await
        }
        Request::ListFlowInstanceNodes => {
            transaction(factory, async |db| {
                db.flows().list_instance_node_refs().await.wired()
            })
            .await
        }
        Request::ScopeValidFlowTargets {
            duration_n,
            duration_kind,
            anchor_date,
            candidates,
        } => {
            let duration = match (duration_n, duration_kind) {
                (Some(n), Some(kind)) => Some((n, kind)),
                _ => None,
            };
            transaction(factory, async |db| {
                flows::valid_targets(db, duration, anchor_date, candidates)
                    .await
                    .wired()
            })
            .await
        }
        Request::ListAllBlockReasons => {
            transaction(factory, async |db| {
                db.block_reasons().list_all().await.wired()
            })
            .await
        }
        Request::McpAccessCatalogue => {
            transaction(factory, async |db| {
                let roots = db.access().roots().await.wired()?;
                let nodes = db.access().catalogue().await.wired()?;
                let candidates = access::resolve::root_candidates(&roots, &nodes);
                Ok(McpAccessCatalogue {
                    roots,
                    nodes,
                    candidates,
                })
            })
            .await
        }
        Request::ListMcpAccess => {
            transaction(factory, async |db| {
                Ok(access::access_map(db).await.wired()?.effective())
            })
            .await
        }
        Request::AddMcpRoot { node_kind, node_id } => {
            transaction(factory, async |db| {
                db.access()
                    .add_root(NodeKey::new(node_kind, node_id))
                    .await
                    .wired()
            })
            .await
        }
        Request::RemoveMcpRoot { node_kind, node_id } => {
            transaction(factory, async |db| {
                db.access()
                    .remove_root(NodeKey::new(node_kind, node_id))
                    .await
                    .wired()
            })
            .await
        }
        Request::CreateSavedTab { request } => {
            transaction(factory, async |db| {
                saved_tabs::create_saved_tab(db, request, now())
                    .await
                    .wired()
            })
            .await
        }
        Request::UpdateSavedTab { id, request } => {
            transaction(factory, async |db| {
                saved_tabs::update_saved_tab(db, id, request).await.wired()
            })
            .await
        }
        Request::DeleteSavedTab { id } => {
            transaction(factory, async |db| {
                saved_tabs::delete_saved_tab(db, id).await.wired()
            })
            .await
        }
        Request::MoveSavedTab { id, request } => {
            transaction(factory, async |db| {
                saved_tabs::move_saved_tab(db, id, request).await.wired()
            })
            .await
        }
        Request::ListAgents => {
            transaction(factory, async |db| {
                agents::service::overview_after_expiry(db, now())
                    .await
                    .map(|(overview, _removed)| overview)
                    .wired()
            })
            .await
        }
        Request::IssueAgentPin => {
            transaction(factory, async |db| {
                agents::service::issue_pin(db, now()).await.wired()
            })
            .await
        }
        Request::ApplyAgentAction { id, action } => {
            transaction(factory, async |db| {
                agents::service::act(db, agents::model::AgentId(id), action)
                    .await
                    .map(|_| ())
                    .wired()
            })
            .await
        }
        Request::SetAgentAccountLocked { label, locked } => {
            transaction(factory, async |db| {
                agents::service::set_account_locked(db, &label, locked)
                    .await
                    .wired()
            })
            .await
        }
        Request::ActPush { request, now: at } => {
            json(push::act::press(factory, &request, at.unwrap_or_else(now)).await?)
        }
        Request::DeleteNodes { nodes } => {
            transaction(factory, async |db| {
                nodes::gestures::delete_nodes(db, &nodes, now()).await
            })
            .await
        }
        Request::RunGesture { name, steps } => {
            transaction(factory, async |db| {
                nodes::gestures::run(db, name, steps, now()).await
            })
            .await
        }
        Request::UndoPress { step } => {
            let gesture = arlesh_core::undo::model::GestureId(step);
            json(push::act::undo(factory, stacks, &gesture, now()).await?)
        }
        Request::Undo => json(arlesh_core::undo::undo(factory, stacks).await.wired()?),
        Request::Redo => json(arlesh_core::undo::redo(factory, stacks).await.wired()?),
        Request::UndoStatus => json(stacks.status()),
    }
}
