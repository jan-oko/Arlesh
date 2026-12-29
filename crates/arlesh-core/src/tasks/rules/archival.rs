//! **Inherited Archival**: what was put away takes everything beneath it with it.
//!
//! Three things are put away at a node and inherited from it: a Task or Commitment archived by
//! hand (Task 269), and an archived Project or Domain (ruled by the user, 2026-12-28: "items under
//! archived projects should be hidden", as a derived property).
//!
//! Only that node is written. Unarchiving it brings the subtree back exactly as it was, because
//! what the subtree reads is derived here, on every board load: every descendant — Tasks, Goals,
//! Commitments, waits and a wait's check tasks, stored or derived — reads as effectively
//! **Archived**, and so is never Overdue.
//!
//! **One exception** (ruled by the user, 2026-12-28: "an in-progress status overrides it back to
//! false (unless archived explicitly on the task)"): a Task reading **In Progress**, or **Doing**,
//! does not inherit it, and what lies beneath such a Task is live with it — until something below
//! is put away in its own right. The walk runs parent to child so it can stop there.
//!
//! It runs once every other lifecycle is in (scope lifecycles, Habit occurrences, waits and the
//! derived statuses), so nothing later re-derives a descendant's Archival over it, and the status
//! the exception reads is the one the board shows. Those derivations never read an inherited
//! Archival, so there is no cycle.

use std::collections::{HashMap, HashSet};

use crate::nodes::id::NodeId;
use crate::tasks::lifecycle::{Archival, ItemLifecycle, Timing};

/// The `node_type` of a Project or Domain row, and of an Aspect or Tag: they share one table and
/// have no lifecycle of their own.
pub const CONTAINER: &str = "domain";

/// The `node_type` of a Habit's own Flow node, which has a lifecycle only when it inherits an
/// archive.
pub const FLOW: &str = "flow";

/// One node of the board's tree, as the inheritance reads it.
#[derive(Debug, Clone, Copy)]
pub struct TreeNode<'rows> {
    /// The kind its lifecycle is keyed under, and its children name as their `parent_type`:
    /// `"task"`, `"goal"`, `"commitment"`, `"expectation"`, [`FLOW`] or [`CONTAINER`].
    pub node_type: &'rows str,
    /// Its id.
    pub id: &'rows NodeId,
    /// Its parent's kind.
    pub parent_type: &'rows str,
    /// Its parent's id.
    pub parent_id: &'rows NodeId,
    /// Whether it is put away in its own right: a Task or Commitment archived by hand, or an
    /// archived Project or Domain. Everything beneath it inherits that.
    pub puts_away: bool,
    /// Whether it is a Task being worked on — In Progress or Doing — which inherits nothing.
    pub in_progress: bool,
}

/// Archives, in `lifecycles`, everything that inherits from a node put away.
///
/// Each descendant's entries are set Archived and cleared of Overdue. One with no entry at all —
/// a delegated Task's wait sends none — gains one, Active, since nothing about its window is known
/// beyond what it already read as. The node put away is not touched: a hand archive's own entry is
/// already Archived, and a container has none.
pub fn inherit(nodes: &[TreeNode<'_>], lifecycles: &mut Vec<ItemLifecycle>) {
    let beneath = inheriting(nodes);
    if beneath.is_empty() {
        return;
    }
    for entry in lifecycles.iter_mut() {
        if beneath.contains(&(entry.node_type.as_str(), &entry.node_id)) {
            entry.archival = Archival::Archived;
            entry.overdue = false;
        }
    }
    let reached: HashSet<(&str, &NodeId)> = lifecycles
        .iter()
        .map(|entry| (entry.node_type.as_str(), &entry.node_id))
        .collect();
    let missing: Vec<ItemLifecycle> = beneath
        .iter()
        .filter(|key| key.0 != CONTAINER && !reached.contains(*key))
        .map(|(node_type, id)| archived_entry(node_type, id))
        .collect();
    lifecycles.extend(missing);
}

/// The `(node_type, id)` of every node that inherits: each one beneath a node put away, down to
/// but not into a Task in progress. Containers are walked through, so what they hold is reached.
fn inheriting<'rows>(nodes: &[TreeNode<'rows>]) -> HashSet<(&'rows str, &'rows NodeId)> {
    let mut children: HashMap<(&str, &NodeId), Vec<&TreeNode<'rows>>> = HashMap::new();
    for node in nodes {
        children
            .entry((node.parent_type, node.parent_id))
            .or_default()
            .push(node);
    }
    let mut beneath = HashSet::new();
    let mut frontier: Vec<(&str, &NodeId)> = nodes
        .iter()
        .filter(|node| node.puts_away)
        .map(|node| (node.node_type, node.id))
        .collect();
    while let Some(parent) = frontier.pop() {
        for child in children.get(&parent).into_iter().flatten() {
            if child.in_progress && !child.puts_away {
                continue;
            }
            // `insert` refusing a node already reached is what ends a corrupt parent loop.
            if beneath.insert((child.node_type, child.id)) {
                frontier.push((child.node_type, child.id));
            }
        }
    }
    beneath
}

/// The entry a node with none gains when an inherited archive reaches it.
fn archived_entry(node_type: &str, id: &NodeId) -> ItemLifecycle {
    ItemLifecycle {
        node_type: node_type.to_string(),
        node_id: id.clone(),
        timing: Timing::Active,
        resolution: None,
        overdue: false,
        verdict: None,
        archival: Archival::Archived,
        archival_conflict: false,
        plan_timing: None,
    }
}

#[cfg(test)]
mod tests;
