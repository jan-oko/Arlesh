//! Stage one of a press: the node it touched, as it now is, before the board is derived (ADR 0017,
//! *Three stages*).
//!
//! Nothing here is written per command. What is painted comes from two things every write has: its
//! answer (the node as the write left it, made by the same Rust that serves the board) and the
//! columns its journal range changed. A field of a named node is painted when a column of that name
//! changed. The one value a row may not show as stored, a Task's status, is painted only where the
//! rule of a leaf ([`reads_as_stored`]) says the board serves it as stored; everything derived waits
//! for the board.

use std::collections::{BTreeSet, HashSet};

use arlesh_core::{
    nodes::id::NodeId,
    tasks::{model::Task, rules::leaf::reads_as_stored},
};
use serde::Serialize;
use serde_json::{Map, Value};

/// The fields of one node the window paints over its board.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PaintedNode {
    /// The node's id, as the board names it.
    pub id: String,
    /// The fields the write changed, with their new values, spelled as the board spells them.
    pub fields: Map<String, Value>,
}

/// What a press shows before the board is derived: a layer over the window's board that goes away
/// when a publication holding `revision` arrives.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ItemPaint {
    /// The run of the Replica's publisher.
    pub epoch: String,
    /// The revision the write is counted at: the first publication at or past it holds it.
    pub revision: u64,
    /// The nodes.
    pub items: Vec<PaintedNode>,
}

/// Told what a press shows at once: the shell turns it into `board-item`.
pub type OnItem = std::sync::Arc<dyn Fn(&ItemPaint) + Send + Sync>;

/// Every object in `answer`, however deep, that is one of the nodes `named`.
fn named_objects<'a>(
    answer: &'a Value,
    named: &HashSet<String>,
    found: &mut Vec<(String, &'a Map<String, Value>)>,
) {
    match answer {
        Value::Object(fields) => match fields.get("id").and_then(Value::as_str) {
            Some(id) if named.contains(id) => found.push((id.to_owned(), fields)),
            _ => fields
                .values()
                .for_each(|inner| named_objects(inner, named, found)),
        },
        Value::Array(items) => items
            .iter()
            .for_each(|item| named_objects(item, named, found)),
        _ => {}
    }
}

/// Whether the field `name` is held in one of the `written` columns: a column of its own name, or
/// several that begin with it (`plan` in `plan_start_id` and `plan_end_id`).
fn holds(written: &BTreeSet<String>, name: &str) -> bool {
    written.iter().any(|column| {
        column
            .strip_prefix(name)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('_'))
    })
}

/// A Task in `object` whose status the board derives, or cannot be told from the row.
fn status_is_derived(object: &Map<String, Value>, has_beneath: bool) -> bool {
    // Only a Task has a compound status, and only its status is derived from what lies beneath.
    if !object.contains_key("compound") {
        return false;
    }
    serde_json::from_value::<Task>(Value::Object(object.clone()))
        .map_or(true, |task| !reads_as_stored(&task, has_beneath))
}

/// The nodes of `answer` that `named` names, each with the fields held in the `written` columns.
/// `has_beneath` says whether anything hangs beneath a node.
pub fn painted(
    answer: &Value,
    named: &HashSet<String>,
    written: &BTreeSet<String>,
    has_beneath: impl Fn(&str) -> bool,
) -> Vec<PaintedNode> {
    let mut found = Vec::new();
    named_objects(answer, named, &mut found);
    found
        .into_iter()
        .filter_map(|(id, object)| {
            let derived = status_is_derived(object, has_beneath(&id));
            let fields: Map<String, Value> = object
                .iter()
                .filter(|(name, _)| name.as_str() != "id" && holds(written, name))
                .filter(|(name, _)| !(derived && name.as_str() == "status"))
                .map(|(name, value)| (name.clone(), value.clone()))
                .collect();
            (!fields.is_empty()).then_some(PaintedNode { id, fields })
        })
        .collect()
}

/// The ids of `named` that are nodes: what [`painted`] asks `has_beneath` about.
pub fn node_ids(named: &HashSet<String>) -> impl Iterator<Item = (String, NodeId)> + '_ {
    named.iter().filter_map(|text| {
        serde_json::from_value::<NodeId>(Value::String(text.clone()))
            .ok()
            .map(|id| (text.clone(), id))
    })
}

#[cfg(test)]
mod tests;
