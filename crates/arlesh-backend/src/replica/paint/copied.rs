//! The paste of a copy, shown before it is written: the nodes the gesture will make, read off the
//! board last published and given the ids the write will give them
//! ([`arlesh_core::nodes::new_id::copy_id`]).
//!
//! What is taken is what a subtree copy carries that the board holds as a stored row: the copied
//! node, every stored node and Flow beneath it, and their template items. A Habit occurrence, what
//! is hung on one and a derived wait hang from a derived id, so the walk from stored ids never
//! reaches them; what the copy makes of those comes with the derived board.

use std::collections::{HashMap, HashSet, VecDeque};

use arlesh_core::{
    mindmap::model::MindmapLoad,
    nodes::{
        gestures::{steps, GestureName},
        id::{parse_row_id, RowId},
        new_id::copy_id_under,
    },
};
use serde_json::{Map, Value};

/// The board's collections of nodes: a row here has an `id` and hangs by a `parent_id`.
const NODES: [&str; 11] = [
    "domains",
    "goals",
    "tasks",
    "commitments",
    "expectations",
    "infos",
    "flows",
    "flow_goals",
    "flow_tasks",
    "flow_commitments",
    "flow_expectations",
];

/// The collections of what is said about a node, each with the fields that name nodes. A row is
/// copied when the first of them names a copied node; the rest follow where they do.
const ABOUT: [(&str, &[&str]); 6] = [
    ("lifecycles", &["node_id"]),
    ("block_reasons", &["owner_id"]),
    // A copy waits on what the original waits on: only the waiting side is the copy's.
    ("task_dependencies", &["task_id"]),
    ("flow_instance_nodes", &["node_id"]),
    ("flow_cycles", &["item_id", "flow_id"]),
    (
        "flow_dependencies",
        &["dependent_id", "flow_id", "depends_on_id"],
    ),
];

/// The nodes a paste of a copy makes, as the board will hold them.
#[derive(Debug, Default, PartialEq)]
pub struct Copied {
    /// The new roots: the nodes the user pasted, which are marked unfinished.
    pub roots: Vec<String>,
    /// The new rows, by the board collection that holds them, and `facts` by node key.
    pub added: Map<String, Value>,
}

/// One node the gesture copies and where it lands.
struct Root {
    id: String,
    kind: String,
    parent_kind: String,
    parent_id: String,
    position: i64,
}

fn roots_of(args: &Value) -> Vec<Root> {
    if serde_json::from_value::<GestureName>(args[0].clone()).ok() != Some(GestureName::Paste) {
        return Vec::new();
    }
    args[1]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|step| step["op"] == "duplicate")
        .filter_map(|step| {
            Some(Root {
                id: step["id"].as_str()?.to_owned(),
                kind: step["kind"].as_str()?.to_owned(),
                parent_kind: step["parent_kind"].as_str()?.to_owned(),
                parent_id: step["parent_id"].as_str()?.to_owned(),
                position: step["position"].as_i64()?,
            })
        })
        .collect()
}

fn rows<'a>(board: &'a Value, collection: &str) -> impl Iterator<Item = &'a Value> {
    board[collection].as_array().into_iter().flatten()
}

/// Every node at or beneath `roots`, by its id.
fn subtree<'a>(board: &'a Value, roots: &[Root]) -> HashSet<&'a str> {
    let mut children: HashMap<&str, Vec<&str>> = HashMap::new();
    let mut held: HashSet<&str> = HashSet::new();
    for row in NODES
        .iter()
        .flat_map(|collection| rows(board, collection))
    {
        let Some(id) = row["id"].as_str() else {
            continue;
        };
        held.insert(id);
        if let Some(parent) = row["parent_id"].as_str() {
            children.entry(parent).or_default().push(id);
        }
    }
    let mut found = HashSet::new();
    let mut next: VecDeque<&str> = roots
        .iter()
        .filter_map(|root| held.get(root.id.as_str()).copied())
        .collect();
    while let Some(id) = next.pop_front() {
        // A derived node has no row to copy, and nothing beneath it is carried.
        if parse_row_id(id).is_err() || !found.insert(id) {
            continue;
        }
        next.extend(children.get(id).into_iter().flatten());
    }
    found
}

/// `row` with every one of `fields` that names a copied node naming the copy.
fn renamed(row: &Value, fields: &[&str], ids: &HashMap<&str, String>) -> Value {
    let mut copy = row.clone();
    for field in fields {
        if let Some(new) = row[*field].as_str().and_then(|old| ids.get(old)) {
            copy[*field] = new.clone().into();
        }
    }
    copy
}

/// Puts a copied root where its step says.
fn land(copy: &mut Value, root: &Root) {
    copy["parent_id"] = root.parent_id.clone().into();
    copy["position"] = root.position.into();
    // A Domain, Project or Tag hangs by id alone.
    if matches!(root.kind.as_str(), "domain" | "project" | "tag") {
        return;
    }
    if let Ok(link) = steps::parent_type(&root.kind, &root.parent_kind) {
        copy["parent_type"] = arlesh_core::nodes::rules::parenting::stored_reference(&link).into();
    }
}

/// The copies the gesture `args` (`run_gesture`'s) will make of nodes on `load`, running under
/// `seed`. `None` for another gesture, and when the board holds nothing it copies.
pub fn copied(args: &Value, seed: RowId, load: &MindmapLoad) -> Option<Copied> {
    let roots = roots_of(args);
    if roots.is_empty() {
        return None;
    }
    let board = serde_json::to_value(load).ok()?;
    let ids: HashMap<&str, String> = subtree(&board, &roots)
        .into_iter()
        .filter_map(|id| {
            let original = parse_row_id(id).ok()?;
            Some((id, copy_id_under(seed, original).to_string()))
        })
        .collect();
    let mut shown = Copied::default();
    for collection in NODES {
        let copies: Vec<Value> = rows(&board, collection)
            .filter_map(|row| {
                let old = row["id"].as_str()?;
                ids.get(old)?;
                let mut copy = renamed(row, &["id", "parent_id", "flow_id", "target_id"], &ids);
                if let Some(root) = roots.iter().find(|root| root.id == old) {
                    land(&mut copy, root);
                    shown.roots.push(ids[old].clone());
                }
                Some(copy)
            })
            .collect();
        if !copies.is_empty() {
            shown.added.insert(collection.to_owned(), copies.into());
        }
    }
    for (collection, fields) in ABOUT {
        let copies: Vec<Value> = rows(&board, collection)
            .filter(|row| {
                let owner = fields.first().and_then(|field| row[*field].as_str());
                owner.is_some_and(|owner| ids.contains_key(owner))
            })
            .map(|row| renamed(row, fields, &ids))
            .collect();
        if !copies.is_empty() {
            shown.added.insert(collection.to_owned(), copies.into());
        }
    }
    let facts: Map<String, Value> = board["facts"]
        .as_object()
        .into_iter()
        .flatten()
        .filter_map(|(key, facts)| {
            let (kind, id) = key.split_once('-')?;
            Some((format!("{kind}-{}", ids.get(id)?), facts.clone()))
        })
        .collect();
    if !facts.is_empty() {
        shown.added.insert("facts".to_owned(), facts.into());
    }
    (!shown.roots.is_empty()).then_some(shown)
}

#[cfg(test)]
mod tests;
