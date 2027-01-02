//! Stage one of a press: the node it touched, as it now is, before the board is derived (ADR 0017,
//! *Three stages*).
//!
//! Nothing here is written per command. What is painted comes from two things every write has: its
//! answer (the node as the write left it, made by the same Rust that serves the board) and the
//! columns its journal range changed. A field of a named node is painted when a column of that name
//! changed. The one value the board may show other than as stored, a Task's status, is painted as
//! the board will serve it, where that can be told without deriving the whole board
//! (`tasks::compound::serve_without_the_board`); everything else derived waits for the board.
//!
//! One press is shown before its write instead: a paste, of a cut ([`moved`]) or of a copy
//! ([`copied()`]).

use std::collections::{BTreeSet, HashMap, HashSet};

use arlesh_core::{
    nodes::gestures::{steps, GestureName},
    tasks::model::Task,
};
use serde::Serialize;
use serde_json::{Map, Value};

mod copied;
pub use copied::{copied, Copied};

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
    /// Whole new rows the window holds beside its board until then, by board collection: the
    /// copies a paste is about to make ([`Copied::added`]).
    #[serde(skip_serializing_if = "Map::is_empty")]
    pub added: Map<String, Value>,
    /// The write these nodes were shown ahead of was refused: the window takes them back.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub withdrawn: bool,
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

/// Only a Task says whether it is compound, and only a Task's status can be other on the board
/// than in its row.
fn is_task(object: &Map<String, Value>) -> bool {
    object.contains_key("compound")
}

/// The Tasks of `answer` that `named` names.
pub fn tasks_in(answer: &Value, named: &HashSet<String>) -> Vec<(String, Task)> {
    let mut found = Vec::new();
    named_objects(answer, named, &mut found);
    found
        .into_iter()
        .filter(|(_, object)| is_task(object))
        .filter_map(|(id, object)| {
            let task = serde_json::from_value(Value::Object(object.clone())).ok()?;
            Some((id, task))
        })
        .collect()
}

/// The nodes of `answer` that `named` names, each with the fields held in the `written` columns.
/// A Task's status is painted as `statuses` says the board will serve it, and not at all when it
/// does not say.
pub fn painted(
    answer: &Value,
    named: &HashSet<String>,
    written: &BTreeSet<String>,
    statuses: &HashMap<String, Value>,
) -> Vec<PaintedNode> {
    let mut found = Vec::new();
    named_objects(answer, named, &mut found);
    found
        .into_iter()
        .filter_map(|(id, object)| {
            let mut fields: Map<String, Value> = object
                .iter()
                .filter(|(name, _)| name.as_str() != "id" && holds(written, name))
                .map(|(name, value)| (name.clone(), value.clone()))
                .collect();
            if is_task(object) && fields.remove("status").is_some() {
                if let Some(status) = statuses.get(&id) {
                    fields.insert("status".to_owned(), status.clone());
                }
            }
            (!fields.is_empty()).then_some(PaintedNode { id, fields })
        })
        .collect()
}

/// Where the paste of a cut puts its nodes, told from the gesture's arguments alone, so it can be
/// shown before the gesture runs: it is the one press whose write takes long enough to be seen.
/// `args` are `run_gesture`'s; another gesture, and a step that is not a move, shows nothing.
pub fn moved(args: &Value) -> Vec<PaintedNode> {
    if serde_json::from_value::<GestureName>(args[0].clone()).ok() != Some(GestureName::Paste) {
        return Vec::new();
    }
    args[1]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(moved_by)
        .collect()
}

fn moved_by(step: &Value) -> Option<PaintedNode> {
    if step["op"] != "move" {
        return None;
    }
    let kind = step["kind"].as_str()?;
    let id = step["id"].as_str()?.to_owned();
    let mut fields = Map::new();
    fields.insert("parent_id".to_owned(), step["parent"].as_str()?.into());
    fields.insert("position".to_owned(), step["position"].as_i64()?.into());
    // A Domain, Project or Tag hangs by id alone.
    if !matches!(kind, "domain" | "project" | "tag") {
        let link = steps::parent_type(kind, step["parent_kind"].as_str()?).ok()?;
        fields.insert("parent_type".to_owned(), link.into());
    }
    Some(PaintedNode { id, fields })
}

#[cfg(test)]
mod tests;
