//! Which nodes a write is *of*: the ones the user changed, not the parents it was made under or
//! the nodes that follow from it. The window marks these while the write is unfinished.
//!
//! Most writes name their node first. The rest are listed here, by the port method's name. A node
//! the write makes is read from its answer, since its arguments need not name it.

use std::collections::BTreeSet;

use arlesh_core::nodes::{
    id::{parse_row_id, NodeId},
    key::DerivedKey,
};
use serde_json::Value;

/// The ids of the nodes the write `name` changes, as the board names them. `args` are the port
/// method's arguments in order and `answer` what the Replica's run of it returned, or null for a
/// write that has not run.
pub fn subjects(name: &str, args: &Value, answer: &Value) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let mut add = |id: &Value| {
        if let Some(id) = id.as_str() {
            found.insert(id.to_owned());
        }
    };
    match name {
        // Writes about agents, not about a node.
        "apply_agent_action" | "set_agent_account_locked" | "" => {}
        // Writes of a Saved Tab, which is no node.
        "create_saved_tab" | "update_saved_tab" | "delete_saved_tab" | "move_saved_tab" => {}
        "run_gesture" => return gesture(&args[1], answer),
        "delete_nodes" => entries(&args[0]).for_each(|node| add(&node["id"])),
        "duplicate_domain" | "duplicate_task" | "duplicate_goal" | "duplicate_info" => {
            add(&answer["copy"]["id"]);
        }
        "duplicate_flow_item" => add(answer),
        "duplicate_flow" | "fork_flow" => add(&answer["id"]),
        "start_flow" => add(&answer["root_id"]),
        "convert_to_flow" => {
            add(&args[1]);
            add(&answer["id"]);
        }
        "send_answer_drafts" => entries(&args[0]["shown"]).for_each(add),
        "set_block_reasons" | "add_mcp_root" | "remove_mcp_root" | "remove_flow_dependency" => {
            add(&args[1]);
        }
        "add_flow_dependency" | "set_flow_item_cycles" => add(&args[2]),
        "update_spawned_wait" | "complete_spawned_wait_check" | "reopen_spawned_wait_check" => {
            add(&spawned_wait(&args[0]));
        }
        name if name.starts_with("create_") => add(&args[0]["id"]),
        _ => add(&args[0]),
    }
    found
}

fn entries(value: &Value) -> impl Iterator<Item = &Value> {
    value.as_array().into_iter().flatten()
}

/// The id of the wait the Task `task` spawned: the board draws it as a node of its own.
fn spawned_wait(task: &Value) -> Value {
    let Some(task) = task.as_str() else {
        return Value::Null;
    };
    let task = match parse_row_id(task) {
        Ok(row) => NodeId::Stored(row),
        Err(_) => return Value::Null,
    };
    Value::String(DerivedKey::SpawnedWait(task).id().to_string())
}

/// What each step of a gesture changes. A step that makes a node answers it; the others name it,
/// perhaps as the node an earlier step made.
fn gesture(steps: &Value, answers: &Value) -> BTreeSet<String> {
    entries(steps)
        .enumerate()
        .filter_map(|(index, step)| {
            let op = step["op"].as_str().unwrap_or_default();
            if op == "duplicate" || op.starts_with("create_") {
                return answers[index]["id"]
                    .as_str()
                    .or_else(|| step["request"]["id"].as_str())
                    .map(str::to_owned);
            }
            if op == "update_spawned_wait" {
                return spawned_wait(&step["task_id"]).as_str().map(str::to_owned);
            }
            let target = ["id", "task_id", "flow_id"]
                .iter()
                .map(|key| &step[*key])
                .find(|value| !value.is_null())
                .unwrap_or(&step["node"]["id"]);
            let made = target["step"]
                .as_u64()
                .and_then(|step| usize::try_from(step).ok())
                .map(|step| &answers[step]["id"]);
            made.unwrap_or(match target.get("id") {
                Some(forked) => forked,
                None => target,
            })
            .as_str()
            .map(str::to_owned)
        })
        .collect()
}

#[cfg(test)]
mod tests;
