//! Full ids and short ids: how an agent names a node, and how a name is read back.
//!
//! A node's **full id** is its id: the UUID a stored row is stored under, or the derived UUID of a
//! Habit occurrence (`nodes::id`). Nothing is hashed here any more (ADR 0017, decision 9): a row
//! that predates UUID identity kept, as its id, the full id it was always shown under.
//!
//! Its **short id** is a handle of 3 hex digits or more, worked out from the nodes the MCP can see
//! **right now**. A time-ordered id (UUID version 7, the kind new nodes get) is named from its
//! **end**, because its first 12 digits are the creation time and every new id starts alike; any
//! other id is named from its **start**, as it always was. Either way the short id is the shortest
//! handle that **no other visible node matches, as a prefix or as a suffix** (cross-kind
//! collisions included), so it reads back to the node it came from.
//!
//! Every id an agent gives is read as a string and matched as a prefix **or a suffix** (3
//! characters or more, hyphens optional) of a visible node's full id. An exact full id wins
//! outright; one match is that node; several are refused as `ambiguous_id`, listing them. Row
//! numbers no longer exist, so an id is never read as one.
//!
//! The trade-off, accepted with the user on 2026-09-24: a short id an agent saw earlier can become
//! ambiguous as nodes are added. It then refuses as `ambiguous_id`, listing the candidates, rather
//! than ever naming the wrong node. For a time-ordered id this is rare (its suffix is random).

use std::collections::HashMap;

use serde::Serialize;
use serde_json::Value;

use crate::{access::model::NodeTable, mindmap::model::MindmapLoad, nodes::id::NodeId};

/// The fewest hex characters a short id has.
const SHORTEST: usize = 3;

/// How many ancestors a candidate's path names before eliding the rest.
const PATH_SEGMENTS: usize = 3;

/// A node's full id: its id as a string.
pub(super) fn full_id(_table: NodeTable, id: &NodeId) -> String {
    id.to_string()
}

/// The hex digits of an id or a prefix of one, lower-cased — `None` when it holds anything else.
fn hex_digits(text: &str) -> Option<String> {
    let digits: String = text
        .chars()
        .filter(|character| *character != '-')
        .collect::<String>()
        .to_ascii_lowercase();
    digits
        .chars()
        .all(|character| character.is_ascii_hexdigit())
        .then_some(digits)
}

/// One node the MCP can see, as an id names it.
#[derive(Debug, Clone, Serialize)]
pub(super) struct Named {
    /// Its shortest unique prefix among the nodes the MCP can see now.
    pub short_id: String,
    /// Its full id.
    pub id: String,
    /// Its row id when stored, its UUID when derived — what the snapshot's `id` field holds.
    pub node_id: NodeId,
    /// `domain`/`project`/`aspect`/`tag`, `goal`, `task`, `commitment`, `expectation`, `info`,
    /// `flow`, `flow_goal`, `flow_task`, `flow_commitment` or `flow_expectation`.
    pub kind: String,
    /// Its title (an Info's body).
    pub title: String,
    /// Its nearest ancestors the MCP can see, outermost first: `Growth › CODE › ARLESH`.
    pub path: String,
    #[serde(skip)]
    pub(super) table: NodeTable,
    #[serde(skip)]
    hex: String,
}

/// Why a quoted id named nothing it can be read as.
#[derive(Debug, Clone)]
pub(super) enum IdRefusal {
    /// No node the MCP can see matches.
    Unknown,
    /// Several do; each is listed.
    Ambiguous(Vec<Named>),
    /// None of the kind asked for does, but this node of another kind would.
    WrongKind(Box<Named>),
}

/// Every node the MCP can see, by full id, with the short id each goes by right now.
#[derive(Debug, Clone, Default)]
pub(super) struct NodeNames {
    /// Sorted by hex digits.
    nodes: Vec<Named>,
    by_node: HashMap<(NodeTable, NodeId), usize>,
}

/// A node by table and id.
type NodeRef = (NodeTable, NodeId);

/// Each node's title and parent, for spelling paths.
type Titles = HashMap<NodeRef, (String, Option<NodeRef>)>;

/// One entry before its short id and path are known.
struct Entry {
    table: NodeTable,
    id: NodeId,
    kind: String,
    title: String,
    parent: Option<(NodeTable, NodeId)>,
}

impl NodeNames {
    /// Names every node in `load` — which the caller has already cut to what the MCP can see, so
    /// a hidden node neither gets a name nor makes anyone else's longer.
    pub fn of(load: &MindmapLoad) -> Self {
        let mut entries: Vec<Entry> = Vec::new();
        let parent = |parent_type: &str, parent_id: NodeId| {
            NodeTable::from_reference(parent_type).map(|table| (table, parent_id))
        };
        for domain in &load.domains {
            entries.push(Entry {
                table: NodeTable::Domain,
                id: NodeId::Stored(domain.id),
                kind: domain.subtype.clone(),
                title: domain.title.clone(),
                parent: domain
                    .parent_id
                    .map(|id| (NodeTable::Domain, NodeId::Stored(id))),
            });
        }
        for goal in &load.goals {
            entries.push(Entry {
                table: NodeTable::Goal,
                id: goal.id.clone(),
                kind: "goal".into(),
                title: goal.title.clone(),
                parent: parent(&goal.parent_type, goal.parent_id.clone()),
            });
        }
        for task in &load.tasks {
            entries.push(Entry {
                table: NodeTable::Task,
                id: task.id.clone(),
                kind: "task".into(),
                title: task.title.clone(),
                parent: parent(&task.parent_type, task.parent_id.clone()),
            });
        }
        for commitment in &load.commitments {
            entries.push(Entry {
                table: NodeTable::Commitment,
                id: commitment.id.clone(),
                kind: "commitment".into(),
                title: commitment.title.clone(),
                parent: parent(&commitment.parent_type, commitment.parent_id.clone()),
            });
        }
        for expectation in &load.expectations {
            entries.push(Entry {
                table: NodeTable::Expectation,
                id: expectation.id.clone(),
                kind: "expectation".into(),
                title: expectation.title.clone(),
                parent: parent(&expectation.parent_type, expectation.parent_id.clone()),
            });
        }
        for info in &load.infos {
            entries.push(Entry {
                table: NodeTable::Info,
                id: NodeId::Stored(info.id),
                kind: "info".into(),
                title: info.body.clone(),
                parent: parent(&info.parent_type, info.parent_id.clone()),
            });
        }
        for flow in &load.flows {
            entries.push(Entry {
                table: NodeTable::Flow,
                id: NodeId::Stored(flow.id),
                kind: "flow".into(),
                title: flow.title.clone(),
                parent: parent(&flow.parent_type, NodeId::Stored(flow.parent_id)),
            });
        }
        for item in &load.flow_goals {
            entries.push(Entry {
                table: NodeTable::FlowGoal,
                id: NodeId::Stored(item.id),
                kind: "flow_goal".into(),
                title: item.title.clone(),
                parent: parent(&item.parent_type, NodeId::Stored(item.parent_id)),
            });
        }
        for item in &load.flow_tasks {
            entries.push(Entry {
                table: NodeTable::FlowTask,
                id: NodeId::Stored(item.id),
                kind: "flow_task".into(),
                title: item.title.clone(),
                parent: parent(&item.parent_type, NodeId::Stored(item.parent_id)),
            });
        }
        for item in &load.flow_commitments {
            entries.push(Entry {
                table: NodeTable::FlowCommitment,
                id: NodeId::Stored(item.id),
                kind: "flow_commitment".into(),
                title: item.title.clone(),
                parent: parent(&item.parent_type, NodeId::Stored(item.parent_id)),
            });
        }
        for item in &load.flow_expectations {
            entries.push(Entry {
                table: NodeTable::FlowExpectation,
                id: NodeId::Stored(item.id),
                kind: "flow_expectation".into(),
                title: item.title.clone(),
                parent: parent(&item.parent_type, NodeId::Stored(item.parent_id)),
            });
        }
        Self::from_entries(entries)
    }

    fn from_entries(entries: Vec<Entry>) -> Self {
        let titles: Titles = entries
            .iter()
            .map(|entry| {
                (
                    (entry.table, entry.id.clone()),
                    (entry.title.clone(), entry.parent.clone()),
                )
            })
            .collect();
        let nodes: Vec<Named> = entries
            .into_iter()
            .map(|entry| {
                let id = full_id(entry.table, &entry.id);
                Named {
                    short_id: String::new(),
                    hex: hex_digits(&id).unwrap_or_default(),
                    id,
                    path: path_above(entry.parent.clone(), &titles),
                    node_id: entry.id,
                    kind: entry.kind,
                    title: entry.title,
                    table: entry.table,
                }
            })
            .collect();
        Self::from_named(nodes)
    }

    /// Sorts `nodes`, gives each its short id and indexes them.
    fn from_named(mut nodes: Vec<Named>) -> Self {
        nodes.sort_by(|left, right| left.hex.cmp(&right.hex));
        let handles = Handles::of(&nodes);
        let short_ids: Vec<String> = nodes
            .iter()
            .enumerate()
            .map(|(index, node)| handles.short_id(&node.hex, |other| other == index))
            .collect();
        for (node, short_id) in nodes.iter_mut().zip(short_ids) {
            node.short_id = short_id;
        }
        let by_node = nodes
            .iter()
            .enumerate()
            .map(|(index, node)| ((node.table, node.node_id.clone()), index))
            .collect();
        Self { nodes, by_node }
    }

    /// Stamps a node's JSON with the ids it goes by — `short_id` and `full_id` beside its `id`.
    /// A node this list does not hold, such as one written a moment ago, gets the short id it
    /// would have among them.
    pub fn stamp(&self, item: &mut Value, table: NodeTable) {
        let Value::Object(fields) = item else {
            return;
        };
        let Some(id) = fields
            .get("id")
            .and_then(|id| serde_json::from_value::<NodeId>(id.clone()).ok())
        else {
            return;
        };
        let full = full_id(table, &id);
        let short = match self.short_id(table, &id) {
            Some(short) => short.to_string(),
            None => self.short_id_among(&full),
        };
        fields.insert("short_id".into(), Value::String(short));
        fields.insert("full_id".into(), Value::String(full));
    }

    /// `value` serialised and [stamped](Self::stamp).
    pub fn stamped(&self, value: impl Serialize, table: NodeTable) -> Value {
        let mut value = serde_json::to_value(value).unwrap_or(Value::Null);
        self.stamp(&mut value, table);
        value
    }

    /// The full id of every node the MCP can see.
    pub fn full_ids(&self) -> std::collections::HashSet<String> {
        self.nodes.iter().map(|node| node.id.clone()).collect()
    }

    /// The short id of one node, when the MCP can see it.
    pub fn short_id(&self, table: NodeTable, id: &NodeId) -> Option<&str> {
        self.by_node
            .get(&(table, id.clone()))
            .and_then(|&index| self.nodes.get(index))
            .map(|node| node.short_id.as_str())
    }

    /// Every Task's, Goal's, Commitment's and Expectation's short id among these nodes, keyed the
    /// way the board keys a node: `task-12`, `goal-3`, `task-<uuid>` for a derived row. What a
    /// "Blocked by …" reason names its target by.
    pub fn short_ids_by_key(&self) -> HashMap<String, String> {
        self.nodes
            .iter()
            .filter(|node| {
                matches!(
                    node.table,
                    NodeTable::Task
                        | NodeTable::Goal
                        | NodeTable::Commitment
                        | NodeTable::Expectation
                )
            })
            .map(|node| {
                (
                    format!("{}-{}", node.table.as_str(), node.node_id),
                    node.short_id.clone(),
                )
            })
            .collect()
    }

    /// The short id the node with full id `full` goes by among these nodes — whether or not it is
    /// one of them, as a node written a moment ago is not. The same rule as a listed node's; a
    /// listed node with the same digits is not counted against it.
    pub fn short_id_among(&self, full: &str) -> String {
        let hex = hex_digits(full).unwrap_or_default();
        Handles::of(&self.nodes).short_id(&hex, |other| {
            self.nodes.get(other).is_some_and(|node| node.hex == hex)
        })
    }

    /// The one node the MCP can see that `text` names, of any kind — see [`resolve_as`].
    ///
    /// [`resolve_as`]: Self::resolve_as
    #[cfg(test)]
    pub fn resolve(&self, text: &str) -> Result<&Named, IdRefusal> {
        self.resolve_as(text, None)
    }

    /// The one node the MCP can see that `text` names, as a node of `table` when one is given.
    ///
    /// `text` is matched as a **prefix or a suffix** — 3 characters or more, hyphens optional — of
    /// a node's full id. An exact full id wins outright. Only nodes of `table` count; when none does but a node of
    /// another kind would, the refusal says which.
    pub fn resolve_as(&self, text: &str, table: Option<NodeTable>) -> Result<&Named, IdRefusal> {
        let text = text.trim();
        let wanted = hex_digits(text).filter(|wanted| wanted.len() >= SHORTEST);
        let by_handle = |node: &&Named| {
            wanted
                .as_deref()
                .is_some_and(|wanted| node.hex.starts_with(wanted) || node.hex.ends_with(wanted))
        };
        let all: Vec<&Named> = self.nodes.iter().filter(by_handle).collect();
        let fits = |node: &&&Named| table.is_none_or(|table| node.table == table);
        let matches: Vec<&Named> = all.iter().filter(fits).copied().collect();
        if let Some(exact) = matches
            .iter()
            .find(|node| wanted.as_deref() == Some(node.hex.as_str()))
        {
            return Ok(*exact);
        }
        match (matches.as_slice(), all.as_slice()) {
            ([one], _) => Ok(*one),
            ([], []) => Err(IdRefusal::Unknown),
            ([], [other, ..]) => Err(IdRefusal::WrongKind(Box::new((*other).clone()))),
            (several, _) => Err(IdRefusal::Ambiguous(
                several.iter().map(|node| (*node).clone()).collect(),
            )),
        }
    }
}

/// Whether `hex` is a time-ordered id: a UUID whose version nibble (the 13th digit) is `7`.
fn is_time_ordered(hex: &str) -> bool {
    hex.len() == UUID_DIGITS && hex.as_bytes().get(VERSION_DIGIT) == Some(&b'7')
}

/// How many hex digits a UUID has.
const UUID_DIGITS: usize = 32;

/// The index of a UUID's version digit among its hex digits.
const VERSION_DIGIT: usize = 12;

/// The ends a short id can be matched by, over the nodes it must be unique among: every node's
/// digits in order, and every node's reversed digits in order, so the nodes sharing a prefix or a
/// suffix sit side by side.
struct Handles<'a> {
    nodes: &'a [Named],
    /// Node indices, by digits (`nodes` is already sorted this way).
    by_start: Vec<usize>,
    /// Reversed digits with the node's index, sorted.
    by_end: Vec<(String, usize)>,
}

impl<'a> Handles<'a> {
    fn of(nodes: &'a [Named]) -> Self {
        let mut by_end: Vec<(String, usize)> = nodes
            .iter()
            .enumerate()
            .map(|(index, node)| (node.hex.chars().rev().collect(), index))
            .collect();
        by_end.sort();
        Self {
            nodes,
            by_start: (0..nodes.len()).collect(),
            by_end,
        }
    }

    /// The shortest handle of `hex` — from its end when time-ordered, from its start otherwise,
    /// 3 digits at least — that matches, as a prefix or a suffix, no node but `is_own` ones.
    fn short_id(&self, hex: &str, is_own: impl Fn(usize) -> bool) -> String {
        let from_end = is_time_ordered(hex);
        let longest = hex.len().max(SHORTEST);
        let length = (SHORTEST..=longest)
            .find(|&length| {
                let handle = match from_end {
                    true => hex.get(hex.len().saturating_sub(length)..),
                    false => hex.get(..length),
                };
                handle.is_none_or(|handle| self.is_unique(handle, &is_own))
            })
            .unwrap_or(longest);
        match from_end {
            true => hex[hex.len().saturating_sub(length)..].to_string(),
            false => hex[..length.min(hex.len())].to_string(),
        }
    }

    /// Whether every node `handle` starts or ends is an own one.
    fn is_unique(&self, handle: &str, is_own: &impl Fn(usize) -> bool) -> bool {
        let reversed: String = handle.chars().rev().collect();
        let starts = self.by_start.partition_point(|&index| {
            self.nodes
                .get(index)
                .is_some_and(|node| node.hex.as_str() < handle)
        });
        let starting = self.by_start[starts..]
            .iter()
            .take_while(|&&index| {
                self.nodes
                    .get(index)
                    .is_some_and(|node| node.hex.starts_with(handle))
            })
            .all(|&index| is_own(index));
        let ends = self
            .by_end
            .partition_point(|(digits, _)| digits.as_str() < reversed.as_str());
        let ending = self.by_end[ends..]
            .iter()
            .take_while(|(digits, _)| digits.starts_with(&reversed))
            .all(|&(_, index)| is_own(index));
        starting && ending
    }
}

/// The titles of the nearest visible ancestors, outermost first — at most [`PATH_SEGMENTS`], with
/// `…` for the rest — the form the server's instructions name roots in.
fn path_above(mut cursor: Option<(NodeTable, NodeId)>, titles: &Titles) -> String {
    let mut segments: Vec<&str> = Vec::new();
    let mut seen: Vec<(NodeTable, NodeId)> = Vec::new();
    let mut elided = false;
    while let Some(key) = cursor {
        let Some((title, parent)) = titles.get(&key) else {
            break;
        };
        if seen.contains(&key) {
            break;
        }
        if segments.len() == PATH_SEGMENTS {
            elided = true;
            break;
        }
        segments.push(title.as_str());
        seen.push(key);
        cursor = parent.clone();
    }
    if elided {
        segments.push("…");
    }
    segments.reverse();
    segments.join(" › ")
}

/// Every node's short id on the **whole** `load` — the app's board, which sees everything — keyed
/// as the board keys a node (see [`NodeNames::short_ids_by_key`]). Unique among every node, so each
/// is also unique among the fewer the MCP can see, and reads back there to the same node.
pub fn board_short_ids(load: &MindmapLoad) -> HashMap<String, String> {
    NodeNames::of(load).short_ids_by_key()
}

#[cfg(test)]
mod tests;
