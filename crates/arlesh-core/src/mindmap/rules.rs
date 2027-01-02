//! The board, derived from what a load read: lifecycles, every Habit's occurrences, waits and
//! compound statuses, Review, and the derived blocks — in the order each reads the last.
//!
//! Pure: [`derive_board`] is a function of the [`BoardSources`] [`super::load_within`] gathers, `now`,
//! the horizon and the capacity lock (ADR 0010).

use crate::nodes::id::RowId;
use std::collections::{HashMap, HashSet};

use chrono::NaiveDateTime;

use crate::{
    domains::model::{Domain, ProjectStatus},
    error::AppError,
    flows::{
        error::FlowError,
        model::Flow,
        occurrences::{derive_habit_from, DerivedRows, HabitSource, Horizon},
    },
    nodes::{
        board::StoredBoard,
        id::NodeId,
        rules::attach::{added_edges_in, attach_children, StoredRows},
        table::HabitFailure,
    },
    tasks::{
        compound::{Board, Rows},
        expectations::EXPECTATION,
        lifecycle::{Archival, ItemLifecycle},
        model::{
            Commitment, CommitmentArchival, Expectation, Goal, Task, TaskArchival, TaskStatus,
        },
        rules::{
            agentic::{AgenticIndex, AgenticRows},
            archival::{self, TreeNode, CONTAINER, FLOW},
            compound::settle_in,
            scope::{derive_item_lifecycles, LifecycleRows, OccurrenceExit},
            waits::wait_windows,
        },
    },
};

use super::{
    model::{FlowHabitEntry, FlowHabitResult, MindmapLoad},
    sources::BoardSources,
};

/// Every Habit's derived rows within `horizon`, and the Habits that failed to derive.
///
/// One Habit failing does not fail the others: its rows are missing, and it is named in the
/// failures so the frontend can say so rather than draw an empty Habit.
fn derive_habits(
    flows: &[Flow],
    mut habits: HashMap<RowId, Result<HabitSource, FlowError>>,
    (stored, agentic): (&StoredBoard, &AgenticIndex),
    now: NaiveDateTime,
    horizon: Horizon,
) -> (DerivedRows, Vec<HabitFailure>) {
    let mut rows = DerivedRows::default();
    let mut failures = Vec::new();
    for flow in flows.iter().filter(|flow| flow.is_habit) {
        let derived = match habits.remove(&flow.id) {
            Some(Ok(source)) => derive_habit_from(flow, source, stored, agentic, now, horizon),
            Some(Err(error)) => Err(error),
            None => Ok(DerivedRows::default()),
        };
        match derived {
            Ok(derived) => rows.extend(derived),
            Err(error) => {
                tracing::warn!(flow_id = %flow.id, error = %error, "habit derivation failed");
                failures.push(HabitFailure {
                    flow_id: flow.id,
                    message: error.to_string(),
                });
            }
        }
    }
    (rows, failures)
}

/// Every Habit as a node of the containment chain: its span and the node its roots hang under. A
/// Habit whose span cannot be worked out is left out here; its derivation reports the failure.
fn habit_edges(
    flows: &[Flow],
    habits: &HashMap<RowId, Result<HabitSource, FlowError>>,
) -> Vec<plans::HabitEdge> {
    let mut edges = Vec::new();
    for flow in flows.iter().filter(|flow| flow.is_habit) {
        let Some(Ok(source)) = habits.get(&flow.id) else {
            continue;
        };
        match source.span(flow) {
            Some(Ok((span, (host_type, host_id)))) => edges.push(plans::HabitEdge {
                flow_id: flow.id,
                title: flow.title.clone(),
                host: facts::content_parent(&host_type, &NodeId::Stored(host_id)),
                span,
            }),
            Some(Err(error)) => {
                tracing::warn!(flow_id = %flow.id, error = %error, "habit span failed");
            }
            None => {}
        }
    }
    edges
}

/// Every node of the board as inherited Archival reads it: what is put away in its own right — a
/// stored Task's or Commitment's hand archive, an archived Project or Domain — and which Tasks are
/// being worked on, by the status the board shows. A Habit occurrence has no archive column: it is
/// archived by a tombstone or by its Habit's archive, which only its lifecycle says, so a derived
/// row whose lifecycle reads Archived is put away too, and what is hung on it inherits that.
fn tree_nodes<'rows>(
    domains: &'rows [Domain],
    container_ids: &'rows [(NodeId, NodeId)],
    tasks: &'rows [Task],
    goals: &'rows [Goal],
    commitments: &'rows [Commitment],
    expectations: &'rows [Expectation],
    lifecycles: &[ItemLifecycle],
) -> Vec<TreeNode<'rows>> {
    let archived_occurrences: HashSet<(&str, &NodeId)> = lifecycles
        .iter()
        .filter(|entry| entry.archival == Archival::Archived && entry.node_id.is_derived())
        .map(|entry| (entry.node_type.as_str(), &entry.node_id))
        .collect();
    let containers = domains
        .iter()
        .zip(container_ids)
        .map(|(domain, (id, parent_id))| TreeNode {
            node_type: CONTAINER,
            id,
            parent_type: CONTAINER,
            parent_id,
            puts_away: domain.status.as_deref() == Some(ProjectStatus::Archived.as_str()),
            in_progress: false,
        });
    let node = |node_type: &'rows str,
                id: &'rows NodeId,
                parent_type: &'rows String,
                parent_id,
                archived_by_hand| TreeNode {
        node_type,
        id,
        parent_type: tree_parent_type(parent_type),
        parent_id,
        puts_away: archived_by_hand || archived_occurrences.contains(&(node_type, id)),
        in_progress: false,
    };
    containers
        .chain(tasks.iter().map(|task| {
            let by_hand = task.archival == TaskArchival::Archived;
            TreeNode {
                in_progress: task.status.reading() == TaskStatus::InProgress,
                ..node(
                    "task",
                    &task.id,
                    &task.parent_type,
                    &task.parent_id,
                    by_hand,
                )
            }
        }))
        .chain(
            goals
                .iter()
                .map(|goal| node("goal", &goal.id, &goal.parent_type, &goal.parent_id, false)),
        )
        .chain(commitments.iter().map(|commitment| {
            let by_hand = commitment.archival == CommitmentArchival::Archived;
            node(
                "commitment",
                &commitment.id,
                &commitment.parent_type,
                &commitment.parent_id,
                by_hand,
            )
        }))
        .chain(expectations.iter().map(|wait| {
            node(
                EXPECTATION,
                &wait.id,
                &wait.parent_type,
                &wait.parent_id,
                false,
            )
        }))
        .collect()
}

/// Each Habit's own Flow node, beside [`tree_nodes`]: it hangs by its own parent and is never put
/// away in the tree's sense — its archived state is the Habit's, not something it passes down (its
/// occurrences hang by their own parents). Its lifecycle is the only one it can have, and it has one
/// only when it inherits an archive. A plain Flow is a template and takes none.
fn habit_nodes<'rows>(
    flows: &'rows [Flow],
    habit_ids: &'rows [(NodeId, NodeId)],
) -> impl Iterator<Item = TreeNode<'rows>> {
    flows
        .iter()
        .filter(|flow| flow.is_habit)
        .zip(habit_ids)
        .map(|(flow, (id, parent_id))| TreeNode {
            node_type: FLOW,
            id,
            parent_type: tree_parent_type(&flow.parent_type),
            parent_id,
            puts_away: false,
            in_progress: false,
        })
}

/// The parent kind the tree is keyed by: the four domains-table subtypes share one.
fn tree_parent_type(parent_type: &str) -> &str {
    match parent_type {
        "goal" | "task" | "commitment" | EXPECTATION => parent_type,
        _ => CONTAINER,
    }
}

/// The board at `now`: what [`super::load_within`] serves, derived from what it read.
///
/// Each kind's list is its **virtual table**: the stored rows with every Habit's occurrences
/// merged in as ordinary rows, and every stored node hung on an occurrence read as that
/// occurrence's child. An agent at capacity blocks its Claim's Agentic Tasks not yet Done with the
/// derived capacity reason.
pub fn derive_board(
    sources: BoardSources,
    now: NaiveDateTime,
    horizon: Horizon,
    blocking: crate::capacity::blocks::Blocking,
) -> Result<MindmapLoad, AppError> {
    let BoardSources {
        domains,
        stored,
        flows,
        flow_goals,
        flow_tasks,
        flow_commitments,
        flow_expectations,
        flow_cycles,
        flow_dependencies,
        mut block_reasons,
        mut task_dependencies,
        flow_instance_nodes,
        habits,
        derived_edges,
    } = sources;
    let habit_edges = habit_edges(&flows, &habits);
    let waits_sources = stored.waits.sources();
    let mut lifecycles = derive_item_lifecycles(
        LifecycleRows {
            tasks: &stored.tasks,
            goals: &stored.goals,
            commitments: &stored.commitments,
            expectations: &stored.expectations,
            ancestry: &stored.ancestry,
            wait_windows: wait_windows(&waits_sources.windows, now)?,
        },
        now,
        OccurrenceExit::Honoured,
    );

    let agentic = AgenticIndex::of(AgenticRows {
        tasks: &stored.tasks,
        goals: &stored.goals,
        commitments: &stored.commitments,
        attachments: &stored.attachments,
        overlays: stored.waits.task_overlays(),
        flows: &flows,
        flow_tasks: &flow_tasks,
        flow_goals: &flow_goals,
        flow_commitments: &flow_commitments,
        flow_expectations: &flow_expectations,
    });
    let (derived, failures) = derive_habits(&flows, habits, (&stored, &agentic), now, horizon);
    let mut goals = stored.goals.clone();
    let mut tasks = stored.tasks.clone();
    let mut commitments = stored.commitments.clone();
    let mut expectations = stored.expectations.clone();
    let mut infos = stored.infos.clone();
    attach_children(
        &stored.children,
        &derived,
        StoredRows {
            tasks: &mut tasks,
            goals: &mut goals,
            commitments: &mut commitments,
            expectations: &mut expectations,
            infos: &mut infos,
        },
    );
    tasks.extend(derived.tasks);
    goals.extend(derived.goals);
    commitments.extend(derived.commitments);
    expectations.extend(derived.expectations);
    lifecycles.extend(derived.lifecycles);
    block_reasons.extend(derived.block_reasons);
    task_dependencies.extend(derived.dependencies);
    // A compound Habit occurrence's status is its Habit's to derive: it decides whether its iteration
    // resolved. The board serves it as derived rather than deriving it again.
    let settled = derived.settled;
    // A wait's rows hang on the Tasks, a Habit's occurrences included. Drawn together with every
    // compound Task's derived status, since each reads the other (see `tasks::compound`):
    // from here on a compound Task's `status` is the one its sub-items give it.
    let settled_board = settle_in(
        &waits_sources,
        &stored.ancestry,
        now,
        Board {
            tasks: &mut tasks,
            goals: &goals,
            commitments: &commitments,
            expectations: &expectations,
            lifecycles: &mut lifecycles,
            settled: &settled,
            instants: &std::collections::HashMap::new(),
            exit: OccurrenceExit::Honoured,
        },
    )?;
    let derived_in_progress = settled_board.derived_in_progress;
    let waits = settled_board.waits;
    tasks.extend(waits.tasks);
    expectations.extend(waits.expectations);
    block_reasons.extend(waits.block_reasons);
    lifecycles.extend(waits.lifecycles);
    // Only now is every parent's Timing in, stored and derived alike.
    crate::tasks::mark_waits_under_pending(&expectations, &mut lifecycles);
    // Every lifecycle is in and every derived status settled: what lies beneath a node put away
    // reads as archived, but for the work in progress (see `tasks::rules::archival`).
    let container_ids: Vec<(NodeId, NodeId)> = domains
        .iter()
        .map(|domain| {
            // An Aspect has no parent; naming itself keeps it out of everyone else's children.
            let parent = domain.parent_id.unwrap_or(domain.id);
            (NodeId::Stored(domain.id), NodeId::Stored(parent))
        })
        .collect();
    let habit_ids: Vec<(NodeId, NodeId)> = flows
        .iter()
        .filter(|flow| flow.is_habit)
        .map(|flow| (NodeId::Stored(flow.id), NodeId::Stored(flow.parent_id)))
        .collect();
    let mut tree = tree_nodes(
        &domains,
        &container_ids,
        &tasks,
        &goals,
        &commitments,
        &expectations,
        &lifecycles,
    );
    tree.extend(habit_nodes(&flows, &habit_ids));
    archival::inherit(&tree, &mut lifecycles);
    // Every status is final now, and every wait drawn: an On Agent Task whose agent has a
    // question open reads Review (see `tasks::review`).
    crate::tasks::review::derive(&mut tasks, &expectations);
    let present: std::collections::HashSet<&NodeId> = tasks
        .iter()
        .map(|task| &task.id)
        .chain(goals.iter().map(|goal| &goal.id))
        .collect();
    let added = added_edges_in(&derived_edges, &present);
    task_dependencies.extend(added);
    // An agent at capacity blocks the Agentic Tasks not yet Done in its Claim — before the Compound block
    // below reads "blocked", so a Compound whose open items the lock blocks is blocked too.
    if !blocking.is_none() {
        let capacity_blocks = crate::capacity::blocks::derive(
            crate::capacity::blocks::Rows {
                domains: &domains,
                goals: &goals,
                tasks: &tasks,
                commitments: &commitments,
                expectations: &expectations,
            },
            &block_reasons,
            &blocking,
        );
        block_reasons.extend(capacity_blocks);
    }
    // Only now is every status final and every edge in: a Compound Task whose open sub-items are
    // all blocked is blocked itself, by a reason derived here (see `tasks::compound::blocked`).
    let compound_blocks = crate::tasks::compound::blocked::derive(
        &Rows {
            tasks: &tasks,
            checks: &[],
            goals: &goals,
            commitments: &commitments,
            expectations: &expectations,
            waits: &[],
            lifecycles: &lifecycles,
            wait_lifecycles: &[],
            settled: &std::collections::HashSet::new(),
            instants: &std::collections::HashMap::new(),
        },
        &block_reasons,
        &task_dependencies,
    );
    block_reasons.extend(compound_blocks);
    // Only now is every row in and every Overdue flag derived: each Task reads its effective
    // Plan, and Start reads where that Plan stands.
    let plans = plans::audit(&plans::PlanRows {
        domains: domains
            .iter()
            .map(|domain| (domain.id, domain.parent_id))
            .collect(),
        goals: &goals,
        tasks: &tasks,
        commitments: &commitments,
        expectations: &expectations,
        lifecycles: &lifecycles,
        habits: &habit_edges,
    });
    plans::stamp_plan_timing(&mut lifecycles, &plans, now);

    let habits = flows
        .iter()
        .map(|flow| FlowHabitEntry {
            flow_id: flow.id,
            flow_title: flow.title.clone(),
            result: match failures.iter().find(|failure| failure.flow_id == flow.id) {
                Some(failure) => FlowHabitResult::Failed {
                    message: failure.message.clone(),
                },
                None => FlowHabitResult::Loaded {},
            },
        })
        .collect();

    Ok(MindmapLoad {
        domains,
        goals,
        tasks,
        commitments,
        expectations,
        infos,
        flows,
        flow_goals,
        flow_tasks,
        flow_commitments,
        flow_expectations,
        flow_cycles,
        flow_dependencies,
        block_reasons,
        task_dependencies,
        flow_instance_nodes,
        lifecycles,
        habits,
        short_ids: std::collections::HashMap::new(),
        facts: std::collections::HashMap::new(),
        agent_activity: None,
        answer_drafts: Vec::new(),
        saved_tabs: Vec::new(),
        plans,
        derived_in_progress,
    })
}

pub mod changes;
pub mod facts;
pub mod plans;
