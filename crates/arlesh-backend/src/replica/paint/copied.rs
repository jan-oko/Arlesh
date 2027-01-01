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
    mindmap::{model::MindmapLoad, rules::changes::Collection},
    nodes::{
        gestures::{steps, GestureName},
        id::{NodeId, RowId},
        new_id::copy_id_under,
    },
};
use serde_json::{Map, Value};

/// What a paste of a copy takes from one of the board's collections.
enum Part {
    /// Nodes: a row here has an `id` and hangs by a `parent_id`.
    Nodes,
    /// What is said about a node, with the fields that name nodes. A row is copied when the first
    /// of them names a copied node; the rest follow where they do.
    About(&'static [&'static str]),
    /// The `facts` map, keyed by node.
    Facts,
    /// Nothing is read ahead of the derived board.
    Nothing,
}

/// What is taken from `collection`. No wildcard: a new collection of the board fails to compile
/// here until it says what a copy carries of it.
fn part(collection: Collection) -> Part {
    match collection {
        Collection::Domains
        | Collection::Goals
        | Collection::Tasks
        | Collection::Commitments
        | Collection::Expectations
        | Collection::Infos
        | Collection::Flows
        | Collection::FlowGoals
        | Collection::FlowTasks
        | Collection::FlowCommitments
        | Collection::FlowExpectations => Part::Nodes,
        Collection::Lifecycles | Collection::FlowInstanceNodes => Part::About(&["node_id"]),
        Collection::BlockReasons => Part::About(&["owner_id"]),
        // A copy waits on what the original waits on: only the waiting side is the copy's.
        Collection::TaskDependencies => Part::About(&["task_id"]),
        Collection::FlowCycles => Part::About(&["item_id", "flow_id"]),
        Collection::FlowDependencies => Part::About(&["dependent_id", "flow_id", "depends_on_id"]),
        Collection::Facts => Part::Facts,
        // A Habit's progress and a short id are worked out for the new node, and neither the
        // agent's activity nor a staged answer is copied.
        Collection::Habits
        | Collection::ShortIds
        | Collection::AgentActivity
        | Collection::AnswerDrafts => Part::Nothing,
    }
}

/// The collections holding nodes.
fn node_collections() -> impl Iterator<Item = &'static str> {
    Collection::ALL
        .into_iter()
        .filter(|collection| matches!(part(*collection), Part::Nodes))
        .map(Collection::as_str)
}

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

/// The row id `id` spells, when it names a stored row. A derived node's id is a UUID too, told apart
/// by its version.
fn stored(id: &str) -> Option<RowId> {
    id.parse::<NodeId>().ok()?.stored()
}

/// Every node at or beneath `roots`, by its id.
fn subtree<'a>(board: &'a Value, roots: &[Root]) -> HashSet<&'a str> {
    let mut children: HashMap<&str, Vec<&str>> = HashMap::new();
    let mut held: HashSet<&str> = HashSet::new();
    for row in node_collections().flat_map(|collection| rows(board, collection)) {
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
        if stored(id).is_none() || !found.insert(id) {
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

/// The board key `key` (`task-{id}`) with its node's copy in place of the node, when it was copied.
fn renamed_key(key: &str, ids: &HashMap<&str, String>) -> Option<String> {
    let (kind, id) = key.split_once('-')?;
    Some(format!("{kind}-{}", ids.get(id)?))
}

/// A node's facts as its copy reads them. The nodes they name are the copy's own where the subtree
/// holds them, except what a Task depends on, which the copy shares with the original. A staged
/// answer is not copied, and the board says what a short id is.
fn copied_facts(facts: &Value, ids: &HashMap<&str, String>) -> Value {
    let mut copy = facts.clone();
    let Some(fields) = copy.as_object_mut() else {
        return copy;
    };
    fields.remove("staged_questions");
    let source = fields.get("plan_source").and_then(Value::as_str);
    if let Some(source) = source.and_then(|source| renamed_key(source, ids)) {
        fields.insert("plan_source".to_owned(), source.into());
        fields.remove("plan_source_short_id");
    }
    let rename = |named: &mut Value| {
        if let Some(new) = named.as_str().and_then(|old| ids.get(old)) {
            *named = new.clone().into();
        }
    };
    if let Some(question) = fields.get_mut("open_question") {
        rename(question);
    }
    if let Some(Value::Array(questions)) = fields.get_mut("open_questions") {
        questions.iter_mut().for_each(rename);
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
        .filter_map(|id| Some((id, copy_id_under(seed, stored(id)?).to_string())))
        .collect();
    let mut shown = Copied::default();
    // A Commitment's copy starts live: the write does not carry the original's archive.
    let revived: HashSet<&str> = rows(&board, Collection::Commitments.as_str())
        .filter(|row| row["archival"] != "live")
        .filter_map(|row| ids.get(row["id"].as_str()?).map(String::as_str))
        .collect();
    for collection in node_collections() {
        let copies: Vec<Value> = rows(&board, collection)
            .filter_map(|row| {
                let old = row["id"].as_str()?;
                ids.get(old)?;
                let mut copy = renamed(row, &["id", "parent_id", "flow_id", "target_id"], &ids);
                if revived.contains(ids[old].as_str()) {
                    copy["archival"] = "live".into();
                }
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
    for collection in Collection::ALL {
        let Part::About(fields) = part(collection) else {
            continue;
        };
        let collection = collection.as_str();
        let copies: Vec<Value> = rows(&board, collection)
            .filter(|row| {
                let owner = fields.first().and_then(|field| row[*field].as_str());
                owner.is_some_and(|owner| ids.contains_key(owner))
            })
            .map(|row| {
                let mut copy = renamed(row, fields, &ids);
                // A row with an id of its own gets one no other row has, until the board says which.
                if let Some(own) = row["id"].as_str().and_then(stored) {
                    copy["id"] = copy_id_under(seed, own).to_string().into();
                }
                if copy["node_id"]
                    .as_str()
                    .is_some_and(|id| revived.contains(id))
                {
                    copy["archival"] = "live".into();
                }
                copy
            })
            .collect();
        if !copies.is_empty() {
            shown.added.insert(collection.to_owned(), copies.into());
        }
    }
    let facts: Map<String, Value> = board["facts"]
        .as_object()
        .into_iter()
        .flatten()
        .filter_map(|(key, facts)| Some((renamed_key(key, &ids)?, copied_facts(facts, &ids))))
        .collect();
    if !facts.is_empty() {
        shown.added.insert("facts".to_owned(), facts.into());
    }
    (!shown.roots.is_empty()).then_some(shown)
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod drift_tests;
