//! Turning a [`MindmapLoad`] into the fact forest the rules read.
//!
//! The load is a bag of rows; the filter needs a tree. This assembles one from the rows' own
//! `(parent_type, parent_id)` links, using the same node-id spelling the frontend does — the four
//! domains-table subtypes share one `domain-<id>` namespace, and goals, tasks, commitments and
//! infos keep their own.
//!
//! # What it covers
//!
//! The real nodes: Aspects, Projects, Domains, Tags, Goals, Tasks, Commitments and Infos. Flows
//! and their items are deliberately left out. A Flow's subtree is assembled in the frontend from
//! the flow, item, cycle and habit-iteration rows — so there is nothing here for a Flow rule to be
//! applied *to*, and
//! pretending otherwise would mean a second, thinner definition of what a Flow node is. A filtered
//! read therefore narrows the real-node sections and passes the flow sections through whole.

use crate::nodes::id::RowId;
use std::collections::{HashMap, HashSet};

use crate::{
    mindmap::model::MindmapLoad,
    nodes::id::NodeId,
    tasks::{
        expectations,
        lifecycle::{Archival, ItemLifecycle, Resolution},
        model::{ExpectationArchival, ExpectationStatus, TaskArchival},
        rules::archival::FLOW,
    },
};

use super::{
    list,
    model::{BoardFilter, NodeFacts, NodeKind},
    tree::{self, FactNode},
};

/// The tree-node id for a domains-table row.
fn domain_id(id: RowId) -> String {
    format!("domain-{id}")
}

/// The tree-node id a content row's `(parent_type, parent_id)` pair names.
///
/// The content tables spell their parent `goal`, `task`, `commitment`, `info`, or one of the four
/// domains-table subtypes — which all share the single `domain-` namespace.
fn content_parent_id(parent_type: &str, parent_id: &NodeId) -> String {
    match parent_type {
        "goal" | "task" | "commitment" | "expectation" | "info" => {
            format!("{parent_type}-{parent_id}")
        }
        _ => format!("domain-{parent_id}"),
    }
}

/// The kind a domains-table `subtype` column names. An unrecognised spelling reads as a plain
/// Domain, which is what the frontend makes of one too.
fn domain_kind(subtype: &str) -> NodeKind {
    match subtype {
        "aspect" => NodeKind::Aspect,
        "project" => NodeKind::Project,
        "tag" => NodeKind::Tag,
        _ => NodeKind::Domain,
    }
}

/// Each item's derived lifecycle, keyed by the `(node_type, node_id)` pair the load sends it under.
fn index_lifecycles(load: &MindmapLoad) -> HashMap<(&str, NodeId), &ItemLifecycle> {
    load.lifecycles
        .iter()
        .map(|lifecycle| {
            (
                (lifecycle.node_type.as_str(), lifecycle.node_id.clone()),
                lifecycle,
            )
        })
        .collect()
}

/// The blocked nodes, and what each blocked Task's unmet dependencies are.
struct BlockIndex {
    /// The node ids that are blocked, for any reason.
    blocked: HashSet<String>,
    /// Each Task's unmet dependencies, as node ids.
    unmet_dependencies: HashMap<String, Vec<String>>,
}

/// The node ids that are blocked: by an explicit block reason, or by a dependency on a Task that
/// is not done or a Goal that is not achieved — and, for the second kind, which dependencies.
///
/// The second half mirrors the frontend's "virtual blockers", which it derives from the same bulk
/// dependency edges — a dependency on something already finished does not block.
fn index_blocked(load: &MindmapLoad) -> BlockIndex {
    let mut blocked: HashSet<String> = load
        .block_reasons
        .iter()
        .map(|reason| format!("{}-{}", reason.owner_type, reason.owner_id))
        .collect();

    let task_status: HashMap<&NodeId, &str> = load
        .tasks
        .iter()
        .map(|task| (&task.id, task.status.as_str()))
        .collect();
    let goal_status: HashMap<&NodeId, &str> = load
        .goals
        .iter()
        .map(|goal| (&goal.id, goal.status.as_str()))
        .collect();
    let expectation_status: HashMap<&NodeId, ExpectationStatus> = load
        .expectations
        .iter()
        .map(|expectation| (&expectation.id, expectation.status))
        .collect();

    let mut unmet_dependencies: HashMap<String, Vec<String>> = HashMap::new();
    // A done Asynchronous task is done: what depends on it does not wait on the wait it spawned
    // (ruled by the user, 2026-09-23).
    for edge in &load.task_dependencies {
        let unmet = match edge.dependency_type.as_str() {
            "task" => task_status
                .get(&edge.dependency_id)
                .is_some_and(|status| *status != "done"),
            "expectation" => expectation_status
                .get(&edge.dependency_id)
                .is_some_and(|status| *status == ExpectationStatus::Pending),
            _ => goal_status
                .get(&edge.dependency_id)
                .is_some_and(|status| *status != "achieved"),
        };
        if unmet {
            let owner = format!("task-{}", edge.task_id);
            blocked.insert(owner.clone());
            unmet_dependencies
                .entry(owner)
                .or_default()
                .push(format!("{}-{}", edge.dependency_type, edge.dependency_id));
        }
    }
    BlockIndex {
        blocked,
        unmet_dependencies,
    }
}

/// Each Task's dependency targets, met or not, as node ids, in the order the edges arrived.
fn index_dependencies(load: &MindmapLoad) -> HashMap<&NodeId, Vec<String>> {
    let mut dependencies: HashMap<&NodeId, Vec<String>> = HashMap::new();
    for edge in &load.task_dependencies {
        dependencies
            .entry(&edge.task_id)
            .or_default()
            .push(format!("{}-{}", edge.dependency_type, edge.dependency_id));
    }
    dependencies
}

/// The node ids with at least one direct child Task whose status is `todo` — what decides whether
/// an in-progress Task still has something under it to start.
fn index_todo_parents(load: &MindmapLoad) -> HashSet<String> {
    load.tasks
        .iter()
        .filter(|task| task.status.is_todo())
        .map(|task| content_parent_id(&task.parent_type, &task.parent_id))
        .collect()
}

/// Builds the fact forest for `load`: one tree per Aspect, in the order the load lists them.
///
/// A row whose parent is not on the board is dropped rather than promoted to a root. An orphan is
/// a database inconsistency, and giving it a place on the board would hide that.
pub fn forest(load: &MindmapLoad) -> Vec<FactNode> {
    let lifecycles = index_lifecycles(load);
    let BlockIndex {
        blocked,
        unmet_dependencies,
    } = index_blocked(load);
    let todo_parents = index_todo_parents(load);
    let derived_in_progress: HashSet<&crate::nodes::id::NodeId> =
        load.derived_in_progress.iter().collect();
    let dependencies = index_dependencies(load);

    let mut facts: Vec<NodeFacts> = Vec::new();
    let mut parents: Vec<Option<String>> = Vec::new();

    for domain in &load.domains {
        let mut node = NodeFacts::new(domain_id(domain.id), domain_kind(&domain.subtype));
        node.status.clone_from(&domain.status);
        node.is_private = domain.is_private;
        facts.push(node);
        parents.push(domain.parent_id.map(domain_id));
    }
    for goal in &load.goals {
        let mut node = NodeFacts::new(format!("goal-{}", goal.id), NodeKind::Goal);
        node.status = Some(goal.status.clone());
        node.is_private = goal.is_private;
        node.tag_ids.clone_from(&goal.tag_ids);
        node.time_scope.clone_from(&goal.time_scope);
        node.is_blocked = blocked.contains(&node.id);
        apply_lifecycle(
            &mut node,
            lifecycles.get(&("goal", goal.id.clone())).copied(),
        );
        facts.push(node);
        parents.push(Some(content_parent_id(&goal.parent_type, &goal.parent_id)));
    }
    for task in &load.tasks {
        let mut node = NodeFacts::new(format!("task-{}", task.id), NodeKind::Task);
        node.status = Some(task.status.as_str().to_string());
        node.agentic = task.status.is_agentic();
        node.is_private = task.is_private;
        node.backlogged = task.archival == TaskArchival::Backlog;
        node.delegated = task.delegate_to.is_some();
        node.tag_ids.clone_from(&task.tag_ids);
        node.time_scope.clone_from(&task.time_scope);
        node.is_blocked = blocked.contains(&node.id);
        node.blocking_dependencies = unmet_dependencies
            .get(&node.id)
            .cloned()
            .unwrap_or_default();
        node.has_todo_child = todo_parents.contains(&node.id);
        node.asynchronous = task.asynchronous;
        node.compound = task.compound;
        node.derived_in_progress = derived_in_progress.contains(&task.id);
        node.dependencies = dependencies.get(&task.id).cloned().unwrap_or_default();
        apply_lifecycle(
            &mut node,
            lifecycles.get(&("task", task.id.clone())).copied(),
        );
        // Planned by its effective Plan: its own, or one it inherits — whose position the
        // lifecycle carries.
        node.planned = task.plan.is_some() || node.plan_timing.is_some();
        facts.push(node);
        parents.push(Some(content_parent_id(&task.parent_type, &task.parent_id)));
    }
    for expectation in &load.expectations {
        let mut node = NodeFacts::new(
            format!("expectation-{}", expectation.id),
            NodeKind::Expectation,
        );
        node.status = Some(expectation.status.as_str().to_string());
        node.is_private = expectation.is_private;
        node.has_check = expectation.check_every.is_some();
        node.agent_waiting = expectation.agentic;
        node.tag_ids.clone_from(&expectation.tag_ids);
        node.time_scope.clone_from(&expectation.time_scope);
        // Its own Time Scope's Timing, and its Archival: the stored archive, or the lifecycle's —
        // released with its window passed, or beneath a hand archive (Task 269).
        let lifecycle = lifecycles.get(&(expectations::EXPECTATION, expectation.id.clone()));
        node.archived = expectation.archival == ExpectationArchival::Archived
            || lifecycle.is_some_and(|lifecycle| lifecycle.archival == Archival::Archived);
        node.timing = lifecycle.map(|lifecycle| lifecycle.timing);
        node.overdue = lifecycle.is_some_and(|lifecycle| lifecycle.overdue);
        facts.push(node);
        parents.push(Some(content_parent_id(
            &expectation.parent_type,
            &expectation.parent_id,
        )));
    }
    for commitment in &load.commitments {
        let mut node = NodeFacts::new(
            format!("commitment-{}", commitment.id),
            NodeKind::Commitment,
        );
        node.is_private = commitment.is_private;
        node.verdict = Some(commitment.verdict);
        node.tag_ids.clone_from(&commitment.tag_ids);
        node.time_scope.clone_from(&commitment.time_scope);
        node.is_blocked = blocked.contains(&node.id);
        apply_lifecycle(
            &mut node,
            lifecycles
                .get(&("commitment", commitment.id.clone()))
                .copied(),
        );
        facts.push(node);
        parents.push(Some(content_parent_id(
            &commitment.parent_type,
            &commitment.parent_id,
        )));
    }
    for info in &load.infos {
        let mut node = NodeFacts::new(format!("info-{}", info.id), NodeKind::Info);
        node.is_private = info.is_private;
        facts.push(node);
        parents.push(Some(content_parent_id(&info.parent_type, &info.parent_id)));
    }

    assemble(&facts, &parents)
}

/// Narrows `load` in place to the nodes `filter` keeps.
///
/// The real-node sections — domains, goals, tasks, commitments and infos — are cut to what the
/// filter kept, and the sections derived from them — lifecycles, block reasons and task
/// dependencies — are cut to match, so nothing in the payload refers to a node the payload no
/// longer carries. The flow sections pass through whole; see this module's own documentation for
/// why a Flow is not something this can judge.
pub fn narrow(load: &mut MindmapLoad, filter: &BoardFilter) {
    let forest = forest(load);
    // A List View question — a pill, or a narrower choice of row kinds — is answered as the List
    // View answers it: the rows that pass, with the chains they hang from.
    let kept = if filter.reads_rows() {
        list::kept_ids_in_forest(&forest, filter)
    } else {
        tree::kept_ids_in_forest(&tree::prune_forest(&forest, filter))
    };
    let keeps = |id: &str| kept.contains(id);

    load.domains.retain(|domain| keeps(&domain_id(domain.id)));
    load.goals
        .retain(|goal| keeps(&format!("goal-{}", goal.id)));
    load.tasks
        .retain(|task| keeps(&format!("task-{}", task.id)));
    load.commitments
        .retain(|commitment| keeps(&format!("commitment-{}", commitment.id)));
    // An agentic wait is not drawn by any view, so no filter keeps it as a row; it travels with the
    // Task it hangs under, which is what an agent reading the payload expects of it.
    load.expectations.retain(|expectation| {
        keeps(&format!("expectation-{}", expectation.id))
            || (expectation.agentic
                && keeps(&content_parent_id(
                    &expectation.parent_type,
                    &expectation.parent_id,
                )))
    });
    load.infos
        .retain(|info| keeps(&format!("info-{}", info.id)));

    // A Flow passes through whole, so its reading stays with it.
    load.lifecycles.retain(|lifecycle| {
        lifecycle.node_type == FLOW
            || keeps(&format!("{}-{}", lifecycle.node_type, lifecycle.node_id))
    });
    load.block_reasons
        .retain(|reason| keeps(&format!("{}-{}", reason.owner_type, reason.owner_id)));
    load.task_dependencies
        .retain(|edge| keeps(&format!("task-{}", edge.task_id)));
}

/// Copies the derived facts a filter reads off a lifecycle. An item with no lifecycle — an
/// unscoped one the derivation skipped — keeps its neutral values.
fn apply_lifecycle(node: &mut NodeFacts, lifecycle: Option<&ItemLifecycle>) {
    let Some(lifecycle) = lifecycle else {
        return;
    };
    node.timing = Some(lifecycle.timing);
    node.plan_timing = lifecycle.plan_timing;
    node.overdue = lifecycle.overdue;
    node.archived = lifecycle.archival == Archival::Archived;
    node.missed = lifecycle.resolution == Some(Resolution::Missed);
}

/// Links the flat facts into trees by their parent ids, keeping each parent's children in the
/// order the rows arrived.
fn assemble(facts: &[NodeFacts], parents: &[Option<String>]) -> Vec<FactNode> {
    let known: HashSet<&str> = facts.iter().map(|node| node.id.as_str()).collect();
    let mut children_of: HashMap<&str, Vec<usize>> = HashMap::new();
    let mut roots: Vec<usize> = Vec::new();

    for (index, parent) in parents.iter().enumerate() {
        match parent.as_deref() {
            None => roots.push(index),
            Some(parent_id) => {
                if let Some(&known_id) = known.get(parent_id) {
                    children_of.entry(known_id).or_default().push(index);
                }
            }
        }
    }

    roots
        .into_iter()
        .filter_map(|index| build(index, facts, &children_of))
        .collect()
}

fn build(
    index: usize,
    facts: &[NodeFacts],
    children_of: &HashMap<&str, Vec<usize>>,
) -> Option<FactNode> {
    let node = facts.get(index)?.clone();
    let children = children_of
        .get(node.id.as_str())
        .map(|indexes| {
            indexes
                .iter()
                .filter_map(|&child| build(child, facts, children_of))
                .collect()
        })
        .unwrap_or_default();
    Some(FactNode::with_children(node, children))
}

#[cfg(test)]
mod tests;
