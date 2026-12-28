//! The part of the stored board that says how one Task reads: the Task and everything beneath it.
//! A status press on a Task with something beneath it derives the board from that part alone, with
//! the board's own derivation ([`crate::mindmap::rules::derive_board`]), so no rule is stated twice
//! and nothing about a Task reads differently. What governs it from above (a Time Scope, its due,
//! whether it is Agentic) is read from the ancestry index, which covers every row.
//!
//! Three things reach into a Task's reading from outside that part, and a Task they touch is left
//! to the whole board ([`Unreadable`]). The corpus in `tasks/compound/tests.rs` fails if the two
//! readings ever disagree.

use std::collections::HashSet;

use crate::{
    domains::model::{Domain, ProjectStatus},
    flows::model::Flow,
    nodes::{
        board::StoredBoard,
        id::{NodeId, RowId},
    },
    tasks::{
        expectations::EXPECTATION,
        model::{CommitmentArchival, TaskArchival},
    },
};

/// Why a Task cannot be read from its own part of the board.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unreadable {
    /// A Habit hangs occurrences on the Task or beneath it: they are not stored rows.
    HabitBeneath,
    /// The Task, or a node above or beneath it, is hung on a Habit occurrence.
    HungOnOccurrence,
    /// Something above the Task is put away. Whether that reaches the Task depends on which
    /// Tasks between them are in progress, which their other sub-items say.
    PutAwayAbove,
    /// The stored board does not hold the Task.
    NotStored,
}

/// A stored node: its kind, as a child's `parent_type` names it, and its row.
type Node = (&'static str, RowId);

/// One stored content node and what it hangs under.
#[derive(Debug, Clone)]
pub struct Link {
    /// Its kind: `task`, `goal`, `commitment` or `expectation`.
    pub kind: String,
    /// Its row.
    pub row: RowId,
    /// The kind of what it hangs under.
    pub parent_type: String,
    /// The row it hangs under.
    pub parent: RowId,
}

/// The kinds a content node can be, as [`Link::kind`] spells them.
const KINDS: [&str; 4] = ["task", "goal", "commitment", EXPECTATION];

/// The rows of `links` that [`cut`] looks at for the Task `task`: it, what is beneath it and what
/// is above it — all that has to be read of the stored board.
pub fn related(links: &[Link], task: RowId) -> HashSet<(&'static str, RowId)> {
    let parents: Vec<NodeId> = links
        .iter()
        .map(|link| NodeId::Stored(link.parent))
        .collect();
    let links: Vec<(Node, &str, &NodeId)> = links
        .iter()
        .zip(&parents)
        .filter_map(|(link, parent)| {
            let kind = KINDS.iter().find(|kind| **kind == link.kind)?;
            Some(((*kind, link.row), link.parent_type.as_str(), parent))
        })
        .collect();
    let top: Node = ("task", task);
    // Both walks start from `top` whether or not there is such a row: only rows are answered.
    let held: HashSet<Node> = links.iter().map(|(node, _, _)| *node).collect();
    let walked: HashSet<Node> = beneath(&links, top)
        .union(&above(&links, top))
        .copied()
        .collect();
    walked.intersection(&held).copied().collect()
}

/// Every content node of `stored` with its parent.
fn links_of(stored: &StoredBoard) -> Vec<(Node, &str, &NodeId)> {
    let mut links = Vec::new();
    for task in &stored.tasks {
        if let Some(row) = task.id.stored() {
            links.push((("task", row), task.parent_type.as_str(), &task.parent_id));
        }
    }
    for goal in &stored.goals {
        if let Some(row) = goal.id.stored() {
            links.push((("goal", row), goal.parent_type.as_str(), &goal.parent_id));
        }
    }
    for commitment in &stored.commitments {
        if let Some(row) = commitment.id.stored() {
            links.push((
                ("commitment", row),
                commitment.parent_type.as_str(),
                &commitment.parent_id,
            ));
        }
    }
    for wait in &stored.expectations {
        if let Some(row) = wait.id.stored() {
            links.push((
                (EXPECTATION, row),
                wait.parent_type.as_str(),
                &wait.parent_id,
            ));
        }
    }
    links
}

/// `node` with every node above it, up to the first container.
fn above(links: &[(Node, &str, &NodeId)], node: Node) -> HashSet<Node> {
    let mut found = HashSet::new();
    let mut at = Some(node);
    while let Some(node) = at {
        if !found.insert(node) {
            break;
        }
        at = links.iter().find(|(child, _, _)| *child == node).and_then(
            |(_, parent_type, parent_id)| {
                let parent = parent_id.stored()?;
                links
                    .iter()
                    .map(|(candidate, _, _)| *candidate)
                    .find(|(kind, row)| kind == parent_type && *row == parent)
            },
        );
    }
    found
}

/// `node` with every node beneath it.
fn beneath(links: &[(Node, &str, &NodeId)], node: Node) -> HashSet<Node> {
    let mut found = HashSet::from([node]);
    let mut frontier = vec![node];
    while let Some((kind, row)) = frontier.pop() {
        for (child, parent_type, parent_id) in links {
            if *parent_type == kind && parent_id.stored() == Some(row) && found.insert(*child) {
                frontier.push(*child);
            }
        }
    }
    found
}

/// Whether anything above `top` is put away: a Task or Commitment of `chain` archived by hand, or
/// an archived Project or Domain over any of them. `top`'s own archive reaches only what is beneath
/// it, which is all read.
fn put_away(
    stored: &StoredBoard,
    domains: &[Domain],
    links: &[(Node, &str, &NodeId)],
    chain: &HashSet<Node>,
    top: Node,
) -> bool {
    let is_above = |kind: &'static str, id: &NodeId| {
        id.stored()
            .is_some_and(|row| (kind, row) != top && chain.contains(&(kind, row)))
    };
    let by_hand = stored
        .tasks
        .iter()
        .any(|task| task.archival == TaskArchival::Archived && is_above("task", &task.id))
        || stored.commitments.iter().any(|commitment| {
            commitment.archival == CommitmentArchival::Archived
                && is_above("commitment", &commitment.id)
        });
    let mut containers: Vec<RowId> = links
        .iter()
        .filter(|(node, parent_type, _)| {
            chain.contains(node)
                && !matches!(*parent_type, "task" | "goal" | "commitment" | EXPECTATION)
        })
        .filter_map(|(_, _, parent_id)| parent_id.stored())
        .collect();
    let mut seen = HashSet::new();
    while let Some(row) = containers.pop() {
        let Some(domain) = domains.iter().find(|domain| domain.id == row) else {
            continue;
        };
        if !seen.insert(row) {
            continue;
        }
        if domain.status.as_deref() == Some(ProjectStatus::Archived.as_str()) {
            return true;
        }
        containers.extend(domain.parent_id);
    }
    by_hand
}

/// `stored` narrowed to the Task `task` and what is beneath it — or why that part cannot say how it
/// reads.
pub fn cut(
    mut stored: StoredBoard,
    domains: &[Domain],
    flows: &[Flow],
    task: RowId,
) -> Result<StoredBoard, Unreadable> {
    let links = links_of(&stored);
    let top: Node = ("task", task);
    if !links.iter().any(|(node, _, _)| *node == top) {
        return Err(Unreadable::NotStored);
    }
    let under = beneath(&links, top);
    let chain = above(&links, top);
    let hosts = |kind: &str, row: RowId| {
        under
            .iter()
            .any(|(under_kind, under_row)| *under_kind == kind && *under_row == row)
    };
    let habit_beneath = flows.iter().filter(|flow| flow.is_habit).any(|flow| {
        hosts(&flow.parent_type, flow.parent_id)
            || flow
                .target_type
                .as_deref()
                .zip(flow.target_id)
                .is_some_and(|(kind, row)| hosts(kind, row))
    });
    if habit_beneath {
        return Err(Unreadable::HabitBeneath);
    }
    let related: HashSet<Node> = under.union(&chain).copied().collect();
    let hung = stored.children.iter().any(|child| {
        related
            .iter()
            .any(|(kind, row)| child.child_type == *kind && child.child_id == *row)
    });
    if hung {
        return Err(Unreadable::HungOnOccurrence);
    }
    if put_away(&stored, domains, &links, &chain, top) {
        return Err(Unreadable::PutAwayAbove);
    }
    drop(links);
    let keep = |kind: &'static str, id: &NodeId| {
        id.stored().is_some_and(|row| under.contains(&(kind, row)))
    };
    stored.tasks.retain(|task| keep("task", &task.id));
    stored.goals.retain(|goal| keep("goal", &goal.id));
    stored
        .commitments
        .retain(|commitment| keep("commitment", &commitment.id));
    stored
        .expectations
        .retain(|wait| keep(EXPECTATION, &wait.id));
    stored.infos.clear();
    stored.children.clear();
    Ok(stored)
}
