//! The predicates themselves: one function per rule, each answering about a single node.
//!
//! These are shared by both surfaces. [`tree`](super::tree) applies them while pruning the
//! Mindmap's tree and [`list`](super::list) applies them to a flat row and its ancestor chain, so
//! the two cannot answer the same node differently.

use crate::nodes::id::RowId;
use std::collections::HashSet;

use crate::{
    scopes::resolve::{interval_contains, Bounds},
    tasks::{
        lifecycle::Timing,
        model::{TimeScope, Verdict},
    },
};

use super::model::{
    BoardFilter, NodeFacts, NodeKind, OverrideMode, Preset, ScopeMatch, TagFilter, TagMode,
    EXPECTATION_PENDING,
};

/// Goal statuses that read as resolved, and so drop out of Plan and Start.
const RESOLVED_GOAL: [&str; 3] = ["achieved", "frozen", "archived"];

/// The Project status that shelves the whole subtree in Plan/Start: the work is deliberately off
/// the table, so unresolved items inside it are neither plannable nor startable.
///
/// `achieved` is deliberately absent — finished work can still hold unfinished items worth
/// surfacing, so it keeps the ordinary ancestor-keeping. An archived Project is not shelved this
/// way: what it holds inherits its archive, but for the work in progress (see [`puts_away_below`]).
const FROZEN_STATUS: &str = "frozen";

/// The status an archived Project or Domain carries.
const ARCHIVED_STATUS: &str = "archived";

/// The status a container falls back to when neither it nor any ancestor carries one.
pub const UNSET_STATUS: &str = "active";

/// Whether a goal status reads as resolved.
fn is_resolved_goal(status: &str) -> bool {
    RESOLVED_GOAL.contains(&status)
}

/// Whether a node is blocked.
///
/// A Task, a Goal or a Commitment can be: a block reason on anything else is not a state the model
/// has, so `is_blocked` is read through this rather than directly, exactly as the frontend reads it
/// through `isNodeBlocked`. A Commitment carries **derived** reasons only — a Habit cooldown's —
/// since no one can write one on it (ruled by the user, 2026-10-02).
pub fn is_blocked(node: &NodeFacts) -> bool {
    matches!(
        node.kind,
        NodeKind::Task | NodeKind::Goal | NodeKind::Commitment
    ) && node.is_blocked
}

/// Under **Start**, what the blocked ancestors above a node still let through beneath them:
/// `None` while no blocked ancestor stands over it, otherwise the ids it may still show.
///
/// A blocked Task or Goal gates its subtree — it stands in the way of everything under it, so
/// nothing there is startable — **except its child dependencies**: a descendant it depends on
/// and has not had met is exactly the work that unblocks it, so the block does not hide it, and
/// that descendant's own subtree comes with it (ruled by the user, 2026-10-01: "a block from a
/// child dependency does not hide that dependency"). Whatever else blocks the ancestor — an
/// explicit reason, a dependency on something outside its subtree — still hides everything else.
pub type BlockGate<'a> = Option<HashSet<&'a str>>;

/// Whether `gate` lets `node` through: no gate stands over it, or the gate names it.
pub fn is_admitted_by(node: &NodeFacts, gate: &BlockGate<'_>) -> bool {
    match gate {
        None => true,
        Some(admitted) => admitted.contains(node.id.as_str()),
    }
}

/// The gate `node`'s children sit under, given the gate `node` itself sits under.
///
/// A node the gate admits lifts it for its whole subtree. A blocked node closes a gate of its
/// own, naming only its unmet dependencies; one that is itself still held by an outer gate
/// narrows that gate to what both name, so neither block is lifted by the other alone. Outside
/// Start nothing is gated.
pub fn gate_below<'a>(
    node: &'a NodeFacts,
    gate: &BlockGate<'a>,
    filter: &BoardFilter,
) -> BlockGate<'a> {
    if filter.preset != Preset::Start {
        return None;
    }
    let inherited = if is_admitted_by(node, gate) {
        None
    } else {
        gate.clone()
    };
    if !is_blocked(node) {
        return inherited;
    }
    let own: HashSet<&str> = node
        .blocking_dependencies
        .iter()
        .map(String::as_str)
        .collect();
    Some(match inherited {
        None => own,
        Some(outer) => outer.intersection(&own).copied().collect(),
    })
}

/// Whether Start holds `node` back for a block: it is blocked itself, or a blocked ancestor's
/// gate does not admit it. Such a node never matches on its own account, but — unlike a
/// hard-hidden one — may still stand on screen as the ancestor of a child dependency its block
/// lets through.
pub fn is_held_by_block(node: &NodeFacts, gate: &BlockGate<'_>, filter: &BoardFilter) -> bool {
    filter.preset == Preset::Start && (is_blocked(node) || !is_admitted_by(node, gate))
}

/// An Archived-status node, or one whose effective Archival was derived as Archived.
///
/// A scope Resolution of Completed or Missed forces the second regardless of done-ness: both
/// render the same archive-box badge, and the Archived pill governs both together. So does a hand
/// archive, a Task's or Commitment's own, which everything beneath it inherits (Task 269).
///
/// A delegated Task is **not** archived (ruled by the user, 2026-10-03): delegation has its own
/// pill, read by [`is_dropped_for_delegation`] and [`type_hard_hidden`].
pub fn is_archived(node: &NodeFacts) -> bool {
    node.status_str() == "archived" || node.archived
}

/// Whether a node is an Agentic Task that reads `status`. The set the List View's Review and On
/// Agent options list.
pub fn reads_agentic(node: &NodeFacts, status: &str) -> bool {
    node.kind == NodeKind::Task && node.agentic && node.status_str() == status
}

/// Whether a node is a Task that reads **Review**: an Agentic Task On Agent with a question or a
/// review of the agent's open.
pub fn reads_review(node: &NodeFacts) -> bool {
    reads_agentic(node, "review")
}

/// A Task held by someone else — a Person.
pub fn is_delegated(node: &NodeFacts) -> bool {
    node.kind == NodeKind::Task && node.delegated
}

/// Whether the **Delegated** pill, left off, drops a delegated Task's own match: under Plan and
/// Start, as it always has — someone else holds it, so it is neither yours to plan nor yours to
/// start. All, Do and Backlog leave it alone, so an in-progress delegated Task still shows under
/// Do (the Zen View drops it by a rule of its own).
///
/// `Include` keeps it, judged by the preset's other rules like any Task; `Exclude` hides it, with
/// its subtree, under every preset — in [`type_hard_hidden`]. What it waits on — its delegation
/// wait — answers the Expectation rules beside it.
pub fn is_dropped_for_delegation(node: &NodeFacts, filter: &BoardFilter) -> bool {
    is_delegated(node)
        && filter.delegated == OverrideMode::Inactive
        && matches!(filter.preset, Preset::Plan | Preset::Start)
}

/// Forces an archived-like node to match when the Archived pill is on `Include`, overriding
/// whatever the active preset would otherwise decide.
///
/// `Exclude` needs no handling here: [`puts_away_below`] answers it earlier.
pub fn with_archived_override(node: &NodeFacts, filter: &BoardFilter, base: bool) -> bool {
    if filter.archived == OverrideMode::Include && is_archived(node) {
        return true;
    }
    base
}

/// Whether `node` is a backlogged Task the active filter hides along with everything beneath it.
///
/// Setting a piece of work aside sets its sub-steps aside too, so it is dropped as a unit rather
/// than kept on screen as the ancestor of live children. Plan and Start hide it; All and Do leave
/// it alone; Backlog is the preset that exists to show it. The pill overrides all of that.
///
/// **Do is deliberate.** Backlog says *not planning this now* and Do asks *what is underway* —
/// different questions a Task can answer yes to at once — so a backlogged in-progress Task still
/// shows under Do. The tension is resolved where it starts instead: setting a Task In Progress
/// takes it out of the Backlog (see [`crate::tasks`]), so the pair is rare rather than hidden.
pub fn is_hidden_backlog(node: &NodeFacts, filter: &BoardFilter) -> bool {
    if !node.backlogged {
        return false;
    }
    match filter.backlog {
        OverrideMode::Exclude => true,
        OverrideMode::Include => false,
        OverrideMode::Inactive => matches!(filter.preset, Preset::Plan | Preset::Start),
    }
}

/// Whether `node` is a Habit occurrence whose window has not opened yet, which every preset but
/// All hides together with everything beneath it.
///
/// This is the Archived shape, not the Archived rule: the backend produces the occurrence and says
/// where its window stands, and the preset decides. All shows it — that is All's whole contract,
/// and a Habit's later-today items are exactly what one looks at All to see.
///
/// Restricted to the occurrences a Habit generates in bulk on purpose. `Pending` is derived for
/// *any* scoped item whose window is still ahead, and a real task scheduled for next week has
/// always shown under Plan — that is what planning is.
///
/// It gates the subtree rather than merely failing its own match, because children nest under
/// their parent's first occurrence: keeping an unopened parent on screen as the ancestor of a
/// child whose own window has opened would draw a row nobody asked for.
///
/// **Backlog hides it like the rest.** An unopened window is not work that was set aside, so the
/// preset that exists to show what you put down has nothing to say about what has not started;
/// `docs/spec/habits.md` names every preset but All.
pub fn is_unopened_occurrence(node: &NodeFacts, filter: &BoardFilter) -> bool {
    if !node.is_habit_occurrence || node.timing != Some(Timing::Pending) {
        return false;
    }
    filter.preset != Preset::All
}

/// Whether `node` is a wait whose window has not begun, which Start hides together with the check
/// tasks beneath it.
///
/// Start hides an item that is not in scope yet exactly as it hides one whose scope has passed
/// (ruled by the user, 2026-09-27), and a wait is no exception: its Timing reads Pending before its
/// own window opens, or — with none of its own — while the window of what it hangs under has not
/// begun (see [`crate::tasks::mark_waits_under_pending`]).
///
/// It **gates** the subtree rather than merely failing its own match, and that is the difference
/// from a Task's rule. A wait's only children are its notes and its check tasks, and a check task
/// is timed by the day it fell due, not by the wait's window — a wait checked on every week from
/// today has a check due today whatever its window says. Failing the wait alone would leave that
/// check on screen, holding the wait as its ancestor. The check schedule itself is not touched:
/// the check is still due, and every other preset still shows it.
///
/// The Archived pill's `Include` still wins for an archived wait, as it does for a lapsed one.
pub fn is_unopened_wait(node: &NodeFacts, filter: &BoardFilter) -> bool {
    if filter.preset != Preset::Start || node.kind != NodeKind::Expectation {
        return false;
    }
    if node.timing != Some(Timing::Pending) {
        return false;
    }
    !(filter.archived == OverrideMode::Include && is_archived(node))
}

/// Whether `node` is a Task that Start hides because its Plan has not begun yet.
///
/// Start asks what can be begun **now**, and a Task scheduled into next week is not that. The
/// Plan's position is the Task's **effective** Plan's — its own, or the one it inherits from the
/// nearest planned node above it (`docs/spec/time-scopes.md`, *Plan inheritance*) — which the
/// backend derives onto the lifecycle, so the filter inherits nothing itself.
///
/// Only a Plan still **ahead** hides. One that has already ended unfulfilled keeps the Task on
/// screen as missed work — a missed slot does not make the work any less startable; the Task's
/// own Time Scope is what decides when it stops being relevant. An unplanned Task is unaffected,
/// as is every other kind.
///
/// It fails the Task's own match rather than gating its subtree, so a sub-step with a current
/// Plan of its own still shows, holding its future-planned parent on screen as its ancestor.
pub fn is_planned_ahead(node: &NodeFacts, filter: &BoardFilter) -> bool {
    filter.preset == Preset::Start
        && node.kind == NodeKind::Task
        && node.plan_timing == Some(Timing::Pending)
}

/// Whether two half-open windows share any instant. Adjacent windows — one ending where the next
/// begins — do not.
fn intervals_overlap(a: Bounds, b: Bounds) -> bool {
    a.0 < b.1 && b.0 < a.1
}

/// Whether `node` is a Task the Plan preset's **scope narrowing** leaves out.
///
/// With [`BoardFilter::plan_scope`] set under [`Preset::Plan`], a Task shows only when its
/// **effective** Time Scope — its own, or `inherited`, the nearest scoped ancestor's, which the
/// walk carries down — matches the scope by [`BoardFilter::scope_match`]:
///
/// - **Contained** (the default): the window lies wholly inside the scope. An **Unscoped** Task —
///   no window of its own or inherited — is inside nothing, and is left out.
/// - **Overlapping**: the window shares any instant with the scope, and an Unscoped Task, which
///   the model defines as always relevant, overlaps every scope.
///
/// Only a Task is narrowed; every other kind answers the preset as before. It fails the Task's own
/// match rather than gating its subtree, so a sub-step inside the scope still shows, holding its
/// wider parent on screen as its ancestor — the ordinary ancestor-keeping.
pub fn is_outside_plan_scope(
    node: &NodeFacts,
    filter: &BoardFilter,
    inherited: Option<&TimeScope>,
) -> bool {
    let Some(scope) = filter.plan_scope else {
        return false;
    };
    if filter.preset != Preset::Plan || node.kind != NodeKind::Task {
        return false;
    }
    let target = scope.bounds();
    let Some(window) = node.time_scope.as_ref().or(inherited) else {
        return filter.scope_match == ScopeMatch::Contained;
    };
    match filter.scope_match {
        ScopeMatch::Contained => !interval_contains(target, window.window()),
        ScopeMatch::Overlapping => !intervals_overlap(target, window.window()),
    }
}

/// Whether `node` is a Frozen Project, which Plan/Start shelve along with everything inside it.
/// The Archived pill has no say: a Frozen Project is not archived.
pub fn is_shelved_container(node: &NodeFacts, filter: &BoardFilter) -> bool {
    matches!(filter.preset, Preset::Plan | Preset::Start)
        && node.kind == NodeKind::Project
        && node.status_str() == FROZEN_STATUS
}

/// Whether the Archived pill's `Exclude` hides `node`.
pub fn is_excluded_archived(node: &NodeFacts, filter: &BoardFilter) -> bool {
    filter.archived == OverrideMode::Exclude && is_archived(node)
}

/// Whether `node` is a Task being worked on — In Progress, or Doing — which no archive above it
/// reaches (ruled by the user, 2026-12-28). One that reads archived is archived on its own.
fn is_work_in_progress(node: &NodeFacts) -> bool {
    node.kind == NodeKind::Task
        && !is_archived(node)
        && matches!(node.status_str(), "in_progress" | "doing")
}

/// Whether `node` is an archived Project or Domain whose branch Plan and Start put away.
fn is_archived_container(node: &NodeFacts, filter: &BoardFilter) -> bool {
    matches!(filter.preset, Preset::Plan | Preset::Start)
        && filter.archived != OverrideMode::Include
        && matches!(node.kind, NodeKind::Project | NodeKind::Domain)
        && node.status_str() == ARCHIVED_STATUS
}

/// Whether `node`, and what lies beneath it, is **put away**: it matches nothing on its own
/// account, and stays on screen only as the ancestor of work that does. `above` says whether an
/// ancestor put it away already.
///
/// The Archived pill's `Exclude` puts away an archived node's branch, and Plan and Start an
/// archived Project's or Domain's. Work in progress ends either one, for itself and what it holds:
/// an inherited archive never reaches it. This is not a hard hide, since that would take the work
/// in progress with it.
pub fn puts_away_below(node: &NodeFacts, above: bool, filter: &BoardFilter) -> bool {
    !is_work_in_progress(node)
        && (above || is_excluded_archived(node, filter) || is_archived_container(node, filter))
}

/// Whether a Flow subtree is hidden as a unit rather than softly, via ancestor-keeping.
///
/// Hard-hiding the Flow node drops its whole item subtree with it.
fn is_flow_hard_hidden(node: &NodeFacts, filter: &BoardFilter) -> bool {
    if !node.kind.is_flow() {
        return false;
    }
    if !filter.show_flow {
        return true;
    }
    if node.kind != NodeKind::Flow {
        return false;
    }
    if filter.preset == Preset::Do {
        return true;
    }
    // An archived Habit leaves Plan and Start as any archived node does, unless the pill includes it.
    if node.archived
        && filter.archived != OverrideMode::Include
        && matches!(filter.preset, Preset::Plan | Preset::Start)
    {
        return true;
    }
    if matches!(filter.preset, Preset::Plan | Preset::Start) && !filter.include_flows {
        return true;
    }
    filter.preset == Preset::Start && node.is_habit_flow
}

/// Whether `node` is hidden outright — its subtree removed, not kept as an ancestor.
///
/// The Archived pill's `Exclude` is not one of these: see [`puts_away_below`].
pub fn type_hard_hidden(node: &NodeFacts, filter: &BoardFilter) -> bool {
    // Outside Private Mode, a private node and everything beneath it are dropped, whatever kind it
    // is.
    if !filter.private_mode && node.is_private {
        return true;
    }
    if node.kind == NodeKind::Info && !filter.show_info {
        return true;
    }
    if is_hidden_backlog(node, filter) {
        return true;
    }
    // The Delegated pill's `Exclude` gates the subtree too, under every preset, Do included.
    if filter.delegated == OverrideMode::Exclude && is_delegated(node) {
        return true;
    }
    if is_shelved_container(node, filter) {
        return true;
    }
    if is_unopened_occurrence(node, filter) {
        return true;
    }
    if is_unopened_wait(node, filter) {
        return true;
    }
    is_flow_hard_hidden(node, filter)
}

/// Whether a Commitment shows under the active preset.
///
/// Its own rule, not a translation of a Task's, because the two kinds resolve the opposite way
/// round. Plan, Start and Do show what is **unresolved** and not archived: what you have yet to judge is what is
/// still live, and a recorded verdict — Kept or Broken alike — is resolved, the way a done Task
/// is. All shows everything, past verdicts included, because looking back over what you kept and
/// broke is the point of keeping the record.
///
/// (Plan once also kept a Broken commitment on screen while its window was open. The user ruled
/// that out on 2026-09-23: a Broken commitment is answered, and Plan hides what is answered.)
///
/// Backlog shows none: a Commitment has no Backlog state to be in.
pub fn passes_commitment_preset(node: &NodeFacts, filter: &BoardFilter) -> bool {
    let verdict = node.verdict.unwrap_or(Verdict::Unresolved);
    match filter.preset {
        Preset::All => true,
        // Plan, Start and Do ask what is live, and an archived Commitment — by hand, beneath a hand
        // archive, or Expired — is not, whatever its verdict (ruled 2026-10-04; Plan joined them
        // after it kept showing one). The Archived pill's Include still brings it back, through the
        // caller's override.
        Preset::Plan | Preset::Start | Preset::Do => {
            verdict == Verdict::Unresolved && !is_archived(node)
        }
        Preset::Backlog => false,
    }
}

/// Whether an Expectation is still being waited on and has not been put away: pending, and not
/// archived.
pub fn is_live_expectation(node: &NodeFacts) -> bool {
    node.status_str() == EXPECTATION_PENDING && !node.archived
}

/// Whether an Expectation is an **agentic wait** — one an agent raised on a Task: a question, a
/// review, or a wait on something else. The app does not draw one anywhere: it stays an Expectation
/// for the agents that read it through the MCP, while the Task it hangs under shows its open
/// question or review on its own card and editor. A wait the user made by hand is not one.
pub fn is_agentic_wait(node: &NodeFacts) -> bool {
    node.kind == NodeKind::Expectation && node.agent_waiting
}

/// Whether an Expectation shows under the active preset.
///
/// A wait is not work, so it answers to its own rule. **All** shows every one. A **pending**, live
/// one shows under **Plan** — it is part of what is in play — and under **Start** while its window
/// is open (neither Pending nor Lapsed), whether or not it is checked on; its check tasks answer the ordinary Task rules
/// beside it. With [`BoardFilter::start_hides_checked_waits`] on (an app-wide setting, off by
/// default), Start shows one only when it has **no** Check every: the check task beneath it is then
/// the thing to start, and stands in for it. Stored and derived waits alike. **Do** and **Backlog**
/// show none: nothing about a wait is
/// underway on your side, and a wait cannot be set aside. A **released** or **archived** one shows
/// under All only.
///
/// The List View's own Expectations option is not a preset and is not answered here; see
/// [`crate::filters::list::passes_expectation_row`].
pub fn passes_expectation_preset(node: &NodeFacts, filter: &BoardFilter) -> bool {
    match filter.preset {
        Preset::All => true,
        Preset::Plan => is_live_expectation(node),
        // A window that has passed, or has not begun, drops out of Start, as a Task's does —
        // unless the wait is Overdue: pending past its window.
        Preset::Start => {
            let hidden_for_its_check = filter.start_hides_checked_waits && node.has_check;
            is_live_expectation(node) && !hidden_for_its_check && is_startable_window(node)
        }
        Preset::Do | Preset::Backlog => false,
    }
}

/// Whether a node's own status satisfies the active preset.
///
/// `inherited_status` is the nearest status-bearing container ancestor's status, used only for
/// containers of their own: a Domain or Aspect can never be given a status — only a Project can —
/// so judging one on its own status alone would make every Domain read as unresolved and keep an
/// achieved Project visible in Plan as their ancestor.
///
/// `under_backlog` says whether some ancestor is a backlogged Task. It matters only to the Backlog
/// preset, which shows a set-aside Task *and its whole subtree*: the sub-steps go with the step.
pub fn passes_status(
    node: &NodeFacts,
    filter: &BoardFilter,
    inherited_status: &str,
    under_backlog: bool,
) -> bool {
    // In any filtered preset a structural container never matches on its own — it shows only when
    // it holds a content match, so an empty or fully-resolved container drops out. The exception
    // is Plan, where an active Aspect/Domain/Project shows alone, because planning may mean adding
    // items to an empty one. Resolved ones, and Tags, stay ancestor-only.
    if filter.preset != Preset::All && node.kind.is_structural() {
        if filter.preset == Preset::Plan && node.kind != NodeKind::Tag {
            let effective = match node.status.as_deref() {
                Some(status) => status,
                None => inherited_status,
            };
            return with_archived_override(node, filter, !is_resolved_goal(effective));
        }
        return false;
    }
    if node.kind == NodeKind::Commitment {
        return with_archived_override(node, filter, passes_commitment_preset(node, filter));
    }
    if node.kind == NodeKind::Expectation {
        return !is_agentic_wait(node)
            && with_archived_override(node, filter, passes_expectation_preset(node, filter));
    }
    match filter.preset {
        // The Archived pill's `Exclude` hides an archived item under All too, but that is
        // `puts_away_below`, which runs first; `Include` is a no-op here.
        Preset::All => true,
        Preset::Plan => passes_plan(node, filter),
        Preset::Start => passes_start(node, filter),
        // Only in-progress Tasks match — and Started ones while the setting says so; of Agentic
        // ones Doing and Review, and On Agent while it is asked for. Goals and structure appear
        // solely as ancestors.
        // An archived Task drops out, by hand, beneath a hand archive, or derived (ruled
        // 2026-10-04), unless the Archived pill includes it.
        Preset::Do => {
            node.kind == NodeKind::Task
                && with_archived_override(
                    node,
                    filter,
                    !is_archived(node) && passes_do_status(node, filter),
                )
        }
        // The inverse of every other preset: only what was deliberately set aside, plus everything
        // beneath it. Structural containers already dropped to ancestor-only above.
        // Archived work is not set aside any more, however it came to be archived (ruled
        // 2026-12-28); the Archived pill's Include brings it back.
        Preset::Backlog => with_archived_override(
            node,
            filter,
            !is_archived(node) && (under_backlog || node.backlogged),
        ),
    }
}

/// Plan's own branch: hide done Tasks and resolved Goals, and anything whose *effective* Archival
/// is Archived — which catches a still-`active` Goal, and any Task, neither of which has a stored
/// status that would say so.
fn passes_plan(node: &NodeFacts, filter: &BoardFilter) -> bool {
    match node.kind {
        NodeKind::Task => {
            !is_dropped_for_delegation(node, filter)
                && with_archived_override(
                    node,
                    filter,
                    node.status_str() != "done" && !is_archived(node),
                )
        }
        NodeKind::Goal => with_archived_override(
            node,
            filter,
            !is_resolved_goal(node.status_str()) && !node.archived,
        ),
        _ => true,
    }
}

/// Whether Start reads a node's window as open: neither still ahead (Pending) nor passed
/// (Lapsed) — or passed, but the node is **Overdue**. An unscoped node, or one no lifecycle was
/// derived for, is always in its window.
///
/// Start shows Overdue items (ruled by the user, 2026-09-30): work that is late is exactly what
/// should be begun now, so a Keep Overdue Task, Goal or wait whose window has passed unfinished
/// stays. The flag already excludes what a lapse archived (Missed) and what is finished, and every
/// other reason to drop out — blocked, backlogged, delegated, a Plan still ahead — is judged on
/// its own, so an Overdue item still drops for any of those.
fn is_startable_window(node: &NodeFacts) -> bool {
    node.overdue || !matches!(node.timing, Some(Timing::Pending | Timing::Lapsed))
}

/// Start's own branch: things that can be begun now.
///
/// Anything whose window has passed drops out, which is why no separate Archival clause is needed
/// — effective Archival only ever becomes Archived once a window has lapsed, or once a Goal says
/// so in its own status. So does anything whose window has **not begun** (ruled by the user,
/// 2026-09-27): what is not in scope yet is no more startable than what has left it. Blocked Tasks
/// and Goals, and what their blocks hold back, are judged by the walk ([`is_held_by_block`]).
///
/// The exception is an **Overdue** item, which stays although its window has passed
/// ([`is_startable_window`]); the flag is never set on an archived or finished one.
///
/// A window still ahead fails the node's **own** match rather than gating its subtree, as a
/// lapsed one and a Plan still ahead ([`is_planned_ahead`]) do. A child with no window of its own
/// reads its parent's, so it is Pending too and drops on its own account; a child whose own
/// window is already open still shows, holding its parent on screen as its ancestor.
fn passes_start(node: &NodeFacts, filter: &BoardFilter) -> bool {
    if !matches!(node.kind, NodeKind::Task | NodeKind::Goal) {
        return true;
    }
    // A delegated Task drops out, Overdue or not, while the Delegated pill is off: nothing someone
    // else holds is yours to start.
    if is_dropped_for_delegation(node, filter) {
        return false;
    }
    // A window outside now drops out — unless the item is Overdue — and so does anything
    // archived: by hand, beneath a hand archive, or derived. Before hand archives every archived
    // Task had a lapsed window, so the window alone caught it; an archived Task with no window
    // does not (ruled 2026-10-04). The Archived pill's Include brings either back.
    if !is_startable_window(node) || is_archived(node) {
        return with_archived_override(node, filter, false);
    }
    if node.kind == NodeKind::Goal {
        return with_archived_override(node, filter, !is_resolved_goal(node.status_str()));
    }
    if node.agentic {
        return passes_agentic_start(node, filter);
    }
    match node.status_str() {
        "done" => false,
        // An in-progress Task with nothing left to start — no direct todo child — drops out.
        "in_progress" => node.has_todo_child,
        // A paused Task is something to pick back up, unless the setting says otherwise.
        "started" => filter.start_shows_started,
        _ => true,
    }
}

/// Start's rule on an **Agentic** Task's status. To Do is there to be claimed, by an agent or the
/// user; Doing is the user's own work, kept while it has something left to start, as In Progress
/// is; **Review** always shows — the agent is idle until the user answers — whatever the Started
/// settings say; **On Agent** only while [`BoardFilter::show_on_agent`] asks for it, since an agent
/// holds it; Done never.
fn passes_agentic_start(node: &NodeFacts, filter: &BoardFilter) -> bool {
    match node.status_str() {
        "todo" => true,
        "doing" => node.has_todo_child,
        "review" => true,
        "on_agent" => filter.show_on_agent,
        _ => false,
    }
}

/// Do's status rule. An ordinary Task: In Progress always, Started only while
/// [`BoardFilter::do_shows_started`] is on — the Zen View asks the same question with its own
/// setting in that field. An **Agentic** Task: Doing and Review always — the user is on it, or the
/// agent is waiting on them — and On Agent only while [`BoardFilter::show_on_agent`] is on.
fn passes_do_status(node: &NodeFacts, filter: &BoardFilter) -> bool {
    match (node.agentic, node.status_str()) {
        (false, "in_progress") => true,
        (false, "started") => filter.do_shows_started,
        (true, "doing" | "review") => true,
        (true, "on_agent") => filter.show_on_agent,
        _ => false,
    }
}

/// The combined tag predicate: `(∪Any) ∧ (∩All) ∧ ¬(∪Exclude)`.
///
/// Only the kinds that can carry tags are judged; everything else passes, because a filter a node
/// cannot answer must not be read as a node that failed it.
pub fn passes_tags(node: &NodeFacts, filter: &BoardFilter) -> bool {
    if filter.tags.is_empty() {
        return true;
    }
    if !matches!(
        node.kind,
        NodeKind::Task | NodeKind::Goal | NodeKind::Commitment | NodeKind::Expectation
    ) {
        return true;
    }
    matches_tag_group(&filter.tags, &node.tag_ids)
}

/// The same formula over a bare list of values, so that a caller with tag ids and no node — a
/// test, or a future pill dimension — reaches the one implementation.
pub fn matches_tag_group(filters: &[TagFilter], tag_ids: &[RowId]) -> bool {
    let has = |id: RowId| tag_ids.contains(&id);
    let mut any = filters.iter().filter(|f| f.mode == TagMode::Any).peekable();
    if any.peek().is_some() && !any.any(|f| has(f.tag_id)) {
        return false;
    }
    if !filters
        .iter()
        .filter(|f| f.mode == TagMode::All)
        .all(|f| has(f.tag_id))
    {
        return false;
    }
    !filters
        .iter()
        .filter(|f| f.mode == TagMode::Exclude)
        .any(|f| has(f.tag_id))
}

/// Whether a node matches the filter on its own, before ancestor-keeping is considered.
pub fn self_matches(
    node: &NodeFacts,
    filter: &BoardFilter,
    inherited_status: &str,
    under_backlog: bool,
) -> bool {
    passes_status(node, filter, inherited_status, under_backlog) && passes_tags(node, filter)
}

#[cfg(test)]
mod tests;
